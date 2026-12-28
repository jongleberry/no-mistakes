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
    uncertain: bool,
}

fn callback(semantic: &Semantic<'_>, arg: &Argument<'_>, hook: bool) -> Option<(Span, bool)> {
    match arg {
        Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_) => {
            Some((arg.span(), false))
        }
        Argument::Identifier(id) if hook => {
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
            let Some((span, ambiguous)) = callback(semantic, arg, hook) else {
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
            } else {
                self.tests.push(body);
            }
        }
    }

    pub(super) fn classify_callbacks(&mut self) {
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
                    projected.uncertain |= hook.uncertain
                        || hook
                            .scope
                            .as_ref()
                            .is_some_and(|scope| !self.suites.contains(scope))
                        || self
                            .uncertain_suites
                            .iter()
                            .any(|s| s.contains(&hook.order[0]));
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
