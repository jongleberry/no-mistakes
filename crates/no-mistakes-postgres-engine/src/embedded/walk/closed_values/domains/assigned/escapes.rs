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

    /// A call may mutate the objects it reaches exactly as an explicit member
    /// write does: a method call on the object itself, and the objects passed
    /// into it. For a member callee like `Object.assign` no local proof either
    /// way exists, so the escape is unconditional. A bare callee the file
    /// itself declares is unproven exactly as far — its body may mutate what
    /// it receives and no sharing edge connects its parameter to the argument
    /// — so the escape records against the callee, resolved once every
    /// declaration is known; an undeclared callee is an import, the helpers
    /// the analysis proves pure, and stays out of it. A constructor is the
    /// same kind of unproven bare callee: its body may mutate what it is
    /// given exactly as a function's may.
    pub(super) fn note_call_escapes(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[oxc_ast::ast::Argument<'_>],
        end: u32,
    ) {
        let expressions: Vec<&Expression<'_>> =
            arguments.iter().filter_map(argument_expression).collect();
        self.note_escapes(callee, &expressions, end);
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
        self.note_escapes(tag, expressions, end);
    }

    fn note_escapes(&mut self, callee: &Expression<'_>, expressions: &[&Expression<'_>], end: u32) {
        // On a later iteration, even a read at the top of the outermost
        // enclosing loop may observe this call. Reads before it stay ordered.
        let end = self.outer_loop.map_or(end, |span| span.start);
        let callee = unwrap_ts_wrappers(callee);
        if let Expression::Identifier(callee) = callee {
            for expression in expressions {
                for root in Self::argument_roots(expression) {
                    self.pending_escapes.push((
                        self.current,
                        root,
                        Some(callee.name.to_string()),
                        end,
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
                self.pending_escapes.push((self.current, root, None, end));
            }
        }
        // Every other callee form — a function literal invoked in place, a
        // conditional or logical selection, a call result — is code no
        // resolution can prove pure: what it receives escapes unproven
        // exactly as a declared callee's arguments do, since nothing
        // connects what the callee is to what it may mutate.
        for expression in expressions {
            for root in Self::argument_roots(expression) {
                self.pending_escapes.push((self.current, root, None, end));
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
    pub(super) fn resolve_escapes(&mut self) {
        for (scope, root, callee, end) in std::mem::take(&mut self.pending_escapes) {
            let owner = self.owner(scope, &root);
            if let Some(callee) = callee {
                let binding = self.owner(scope, &callee);
                if !self.scopes[binding].names.contains(&callee) {
                    continue;
                }
                // Keep the capture guard conservative for the object itself.
                // Only a selected property can use the read-only proof.
                if self.is_reader(binding, &callee) {
                    self.scopes[owner].mutated.insert(root);
                    continue;
                }
            }
            let start = if self.scopes[owner].var == self.scopes[scope].var {
                end
            } else {
                0
            };
            let target = &mut self.scopes[owner];
            target.mutated.insert(root.clone());
            let first = target.escaped.entry(root).or_insert(start);
            *first = (*first).min(start);
        }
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
