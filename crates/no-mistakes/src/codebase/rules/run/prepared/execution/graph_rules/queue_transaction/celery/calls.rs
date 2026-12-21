use super::bindings::{resolve_expr, task_target, Binding, Scope};
use super::walk::Violation;
use no_mistakes_dynamodb_engine::python::syntax::{line_number, pos_or_kwarg, str_literal};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;

pub(super) fn find_calls(
    source: &str,
    targets: &Targets<'_>,
    expr: &Expr,
    scope: &Scope,
    out: &mut Vec<Violation>,
) {
    let mut visitor = CallFinder {
        source,
        targets,
        scope,
        out,
    };
    visitor.visit_expr(expr);
}

struct CallFinder<'a, 'b, 'c> {
    source: &'a str,
    targets: &'a Targets<'b>,
    scope: &'a Scope,
    out: &'c mut Vec<Violation>,
}

impl<'ast> Visitor<'ast> for CallFinder<'_, '_, '_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if matches!(expr, Expr::Lambda(_)) {
            return;
        }
        if let Expr::Call(call) = expr {
            self.check_call(call);
        }
        visitor::walk_expr(self, expr);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FindingKind {
    Definite(Option<String>),
    Unanalyzable,
}

impl CallFinder<'_, '_, '_> {
    fn check_call(&mut self, call: &ExprCall) {
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        let static_method = match attr.attr.as_str() {
            "send_task" => "send_task",
            "delay" => "delay",
            "apply_async" => "apply_async",
            _ => return,
        };
        if !self.targets.publishers.contains(&("celery", static_method)) {
            return;
        }
        let line = line_number(self.source, call.range().start().to_u32());
        let receiver = resolve_expr(&attr.value, self.scope);
        if static_method == "send_task" {
            match receiver {
                Some(Binding::CeleryApp) => {
                    let task = pos_or_kwarg(call, 0, "name").and_then(str_literal);
                    self.out
                        .push((line, "send_task", FindingKind::Definite(task)));
                }
                Some(b) if b.is_external() => {
                    self.out
                        .push((line, "send_task", FindingKind::Unanalyzable));
                }
                _ => {}
            }
            return;
        }
        if let Some(task) = task_target(&attr.value, self.scope, self.targets) {
            self.out
                .push((line, static_method, FindingKind::Definite(Some(task))));
        } else if receiver.is_some_and(|b| b.is_external()) {
            self.out
                .push((line, static_method, FindingKind::Unanalyzable));
        }
    }
}
