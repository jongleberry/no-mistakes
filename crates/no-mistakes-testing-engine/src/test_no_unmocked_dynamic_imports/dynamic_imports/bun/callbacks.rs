use super::{execution::sites, Bun};
use oxc_ast::{
    ast::{Argument, Expression},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use std::ops::Range;

#[derive(Clone)]
pub(super) struct Hook {
    pub body: Range<u32>,
    pub each: bool,
    pub order: Vec<u32>,
    scope: Option<Range<u32>>,
    pub uncertain: bool,
}

fn callback(semantic: &Semantic<'_>, arg: &Argument<'_>, named: bool) -> Option<(Span, bool)> {
    match arg {
        Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_) => {
            Some((arg.span(), false))
        }
        Argument::Identifier(id) if named => {
            let scopes = semantic.scoping();
            let symbol = scopes.get_reference(id.reference_id.get()?).symbol_id()?;
            let decl = semantic.nodes().kind(scopes.symbol_declaration(symbol));
            let span = match decl {
                AstKind::Function(f) if !f.generator => f.span,
                AstKind::VariableDeclarator(v) => match v.init.as_ref()?.get_inner_expression() {
                    Expression::ArrowFunctionExpression(f) => f.span,
                    Expression::FunctionExpression(f) if !f.generator => f.span,
                    _ => return None,
                },
                _ => return None,
            };
            Some((span, scopes.symbol_is_mutated(symbol)))
        }
        _ => None,
    }
}

impl Bun {
    pub(super) fn record_callbacks(
        &mut self,
        semantic: &Semantic<'_>,
        name: &str,
        parent: oxc_semantic::NodeId,
        receiver: oxc_semantic::NodeId,
    ) {
        let nodes = semantic.nodes();
        if !matches!(
            name,
            "test" | "it" | "beforeEach" | "beforeAll" | "describe"
        ) {
            return;
        }
        let AstKind::CallExpression(call) = nodes.kind(parent) else {
            return;
        };
        if call.callee.span().start != nodes.get_node(receiver).span().start {
            return;
        }
        let mut outer = call;
        if let AstKind::CallExpression(next) = nodes.parent_kind(parent) {
            if next.callee.span().start == call.span.start {
                outer = next;
            }
        }
        let hook = matches!(name, "beforeEach" | "beforeAll");
        for arg in &outer.arguments {
            let Some((span, ambiguous)) = callback(semantic, arg, name != "describe") else {
                continue;
            };
            let body = span.start..span.end;
            if hook || name == "describe" {
                let locations = sites(semantic, outer.node_id.get(), outer.span.start);
                let conditional =
                    ambiguous || locations.iter().all(|site| site.expanded || site.uncertain);
                if hook {
                    for site in locations.into_iter().filter(|site| !site.expanded) {
                        self.hooks.push(Hook {
                            body: body.clone(),
                            each: name == "beforeEach",
                            order: site.position,
                            scope: site.scope,
                            uncertain: ambiguous || site.uncertain,
                        });
                    }
                } else {
                    if conditional {
                        self.uncertain_suites.push(body.clone());
                    }
                    self.suites.push(body);
                }
            } else if !ambiguous {
                self.tests.push((body, outer.span.start));
            }
        }
    }

    pub(super) fn classify_callbacks(&mut self) {
        for hook in &mut self.hooks {
            hook.uncertain |= hook
                .scope
                .as_ref()
                .is_some_and(|scope| !self.suites.contains(scope))
                || self
                    .uncertain_suites
                    .iter()
                    .any(|s| s.contains(&hook.order[0]));
        }
        for mut registration in std::mem::take(&mut self.registrations) {
            if let Some(scope) = &registration.scope {
                if self.suites.contains(scope) {
                    registration.collection = true;
                    registration.uncertain |= self
                        .uncertain_suites
                        .iter()
                        .any(|s| s.contains(&scope.start));
                }
                let mut matched = false;
                for hook in self.hooks.iter().filter(|h| &h.body == scope) {
                    // The runner call determines suite membership and phase order.
                    // A named callback can be declared outside the suite or reused.
                    let suite = self
                        .suites
                        .iter()
                        .filter(|s| s.contains(&hook.order[0]))
                        .max_by_key(|s| s.start)
                        .cloned()
                        .unwrap_or(0..u32::MAX);
                    let mut projected = registration.clone();
                    projected.hook = Some((suite, hook.each, hook.order.clone()));
                    projected.uncertain |= hook.uncertain;
                    self.registrations.push(projected);
                    matched = true;
                }
                if matched || (registration.expanded && !registration.collection) {
                    continue;
                }
            }
            self.registrations.push(registration);
        }
    }
}

impl super::Registration {
    pub(super) fn active(
        &self,
        position: &[u32],
        test: Option<u32>,
        hook: Option<&Hook>,
        collection: bool,
        suites: &[std::ops::Range<u32>],
    ) -> bool {
        let offset = position[0];
        // Bun drains describe callbacks after the test module, before hooks and tests.
        if self.collection {
            return test.is_some()
                || hook.is_some()
                || (collection && position >= self.after.as_slice());
        }
        if let Some((suite, each, order)) = &self.hook {
            if suite.contains(&hook.map_or(test.unwrap_or(offset), |h| h.order[0])) {
                if test.is_some() {
                    return true;
                }
                if let Some(target) = hook {
                    // All beforeAll hooks run before beforeEach. Within each phase,
                    // ancestors run first, then siblings in declaration order.
                    let nested = suites
                        .iter()
                        .any(|s| s.start > suite.start && s.contains(&target.order[0]));
                    if *each != target.each {
                        return target.each;
                    }
                    if nested || *order < target.order {
                        return true;
                    }
                }
            }
        }
        match &self.scope {
            Some(range) => range.contains(&offset) && position >= self.after.as_slice(),
            None => {
                test.is_some() || hook.is_some() || collection || position >= self.after.as_slice()
            }
        }
    }
}
