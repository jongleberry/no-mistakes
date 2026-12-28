//! The call-escape scan: what a callee may do to the objects it reaches.

use super::{unwrap_ts_wrappers, Assigned};
use oxc_ast::ast::Expression;

impl Assigned {
    /// Every local object an argument hands the callee: the root behind a
    /// member chain exactly as a bare argument, and every shared source an
    /// inline container stores — the object behind `{ options }` escapes
    /// through the call exactly as `options` itself does.
    fn argument_roots(expression: &Expression<'_>) -> Vec<String> {
        let mut roots = Vec::new();
        super::root_names::write_root_names(expression, &mut roots);
        super::shares::collect_shared(expression, &mut roots);
        roots.sort();
        roots.dedup();
        roots
    }

    /// Resolve bare callees after declarations. Member calls can mutate
    /// both their receiver and their arguments.
    pub(super) fn note_call_escapes(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[oxc_ast::ast::Argument<'_>],
        end: u32,
    ) {
        if matches!(unwrap_ts_wrappers(callee), Expression::Identifier(_)) && arguments.len() > 1 {
            // A spread makes the positions of every later argument uncertain.
            use crate::embedded::tags::fragments::Source;
            let mut sources: Vec<_> = arguments
                .iter()
                .map_while(|arg| arg.as_expression().map(Source::of))
                .collect();
            if sources.len() < arguments.len() {
                sources.push(Source::Spread);
            }
            self.fragments.arguments.insert(end, sources);
        }
        let expressions: Vec<&Expression<'_>> =
            arguments.iter().filter_map(argument_expression).collect();
        self.note_escapes(callee, &expressions, end, 0);
    }

    /// A tagged-template invocation is the same kind of call: the tag may
    /// mutate every interpolation exactly as a callee may mutate its
    /// arguments, and a bare tag the file declares is unproven as far.
    pub(super) fn note_tag_escapes(
        &mut self,
        tag: &Expression<'_>,
        expressions: &[&Expression<'_>],
        end: u32,
    ) {
        self.note_escapes(tag, expressions, end, 1);
    }

    fn note_escapes(
        &mut self,
        callee: &Expression<'_>,
        expressions: &[&Expression<'_>],
        end: u32,
        offset: usize,
    ) {
        let timing = (self.loops.current, end);
        let callee = unwrap_ts_wrappers(callee);
        if let Expression::Identifier(callee) = callee {
            for (index, expression) in expressions.iter().enumerate() {
                let argument = match unwrap_ts_wrappers(expression) {
                    Expression::Identifier(id) => Some((index + offset, id.span.start)),
                    _ => None,
                };
                for root in Self::argument_roots(expression) {
                    self.pending_escapes.push((
                        self.current,
                        root,
                        Some((callee.name.to_string(), argument)),
                        timing,
                    ));
                }
            }
            return;
        }
        // A member callee may mutate its receiver or the objects passed in,
        // as `Object.assign` does: the receiver and the arguments both join
        // the writes.
        let object = match callee {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ComputedMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        if let Some(object) = object {
            let mut roots = Vec::new();
            super::root_names::write_root_names(object, &mut roots);
            for root in roots {
                self.pending_escapes
                    .push((self.current, root, None, timing));
            }
        }
        // Every other callee form — a function literal invoked in place, a
        // conditional or logical selection, a call result — is code no
        // resolution can prove pure: what it receives escapes unproven
        // exactly as a declared callee's arguments do, since nothing
        // connects what the callee is to what it may mutate.
        for expression in expressions {
            for root in Self::argument_roots(expression) {
                self.pending_escapes
                    .push((self.current, root, None, timing));
            }
        }
    }
}

/// What an argument passes: itself, or what a spread spreads — the operand's
/// elements reach the callee exactly as direct arguments do.
fn argument_expression<'a>(argument: &'a oxc_ast::ast::Argument<'a>) -> Option<&'a Expression<'a>> {
    match argument {
        oxc_ast::ast::Argument::SpreadElement(spread) => Some(&spread.argument),
        other => other.as_expression(),
    }
}

impl Assigned {
    /// Imports are checked by completion. Local functions need a read-only
    /// proof. Across a function boundary source order cannot prove that the
    /// read ran first, so treat the object as escaped from the start.
    pub(super) fn resolve_escapes(
        &mut self,
        components: &super::components::Components,
        tags: Option<&crate::embedded::tags::SqlTagNames>,
    ) {
        for (scope, root, callee, (enclosing, end)) in std::mem::take(&mut self.pending_escapes) {
            let owner = self.owner(scope, &root);
            let start = if self.scopes[owner].var == self.scopes[scope].var {
                self.loops
                    .start(enclosing, end, components.earliest_scope(owner, &root))
            } else {
                0
            };
            if let Some((callee, argument)) = callee {
                let binding = self.owner(scope, &callee);
                if !self.scopes[binding].names.contains(&callee) {
                    continue;
                }
                if let (Some(tags), Some((index, object))) = (tags, argument) {
                    self.fragments.note(
                        tags,
                        (binding, callee.as_str()),
                        index,
                        object,
                        (start, end),
                    );
                }
                // Keep the capture guard conservative for the object itself.
                // Only a selected property can use the read-only proof.
                if self.is_reader(binding, &callee) {
                    self.scopes[owner].mutated.insert(root);
                    continue;
                }
            }
            let target = &mut self.scopes[owner];
            target.mutated.insert(root.clone());
            let first = target.escaped.entry(root).or_insert(start);
            *first = (*first).min(start);
        }
        self.fragments.arguments = Default::default();
    }
}

impl Assigned {
    pub(super) fn note_effect(&mut self, kind: oxc_ast::AstKind<'_>) {
        use oxc_ast::AstKind;
        // Record completion, so a projection's own map call cannot invalidate
        // its receiver. Static blocks and namespaces run at module evaluation.
        if matches!(
            kind,
            AstKind::CallExpression(_)
                | AstKind::AwaitExpression(_)
                | AstKind::NewExpression(_)
                | AstKind::TaggedTemplateExpression(_)
        ) && !self.scopes[self.current].deferred
            && self.deferred_inits == 0
        {
            use oxc_span::GetSpan;
            self.effects.insert(kind.span().end);
        }
    }
}

pub(super) type Escape = (
    usize,
    String,
    Option<(String, Option<(usize, u32)>)>,
    (Option<usize>, u32),
);

pub(super) use super::loops::Loops;
