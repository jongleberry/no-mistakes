use super::bindings::{resolve_expr, task_target, Binding, Scope};
use super::scope::{uncertain_matches_pair, TxState};
use super::walk::Violation;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    as_comprehension, classify_expr, hide_target, visit_defaults, ExprKind,
};
use no_mistakes_dynamodb_engine::python::syntax::{line_number, pos_or_kwarg, str_literal};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;

use ruff_python_ast::{Comprehension, Expr, ExprCall};
use ruff_text_size::Ranged;

pub(super) fn find_calls(
    source: &str,
    targets: &Targets<'_>,
    expr: &Expr,
    scope: &Scope,
    in_tx: TxState,
    out: &mut Vec<Violation>,
) {
    inspect_calls(source, targets, expr, &mut scope.clone(), in_tx, out, false);
}

pub(super) fn inspect_calls(
    source: &str,
    targets: &Targets<'_>,
    expr: &Expr,
    scope: &mut Scope,
    in_tx: TxState,
    out: &mut Vec<Violation>,
    conditional: bool,
) {
    no_mistakes_dynamodb_engine::python::scope_flow::evaluate(
        expr,
        scope,
        conditional,
        resolve_expr,
        |e, current| {
            CallFinder {
                source,
                targets,
                scope: current,
                in_tx,
                out,
            }
            .inspect(e);
        },
    );
}

struct CallFinder<'a, 'b, 'c> {
    source: &'a str,
    targets: &'a Targets<'b>,
    scope: &'a Scope,
    in_tx: TxState,
    out: &'c mut Vec<Violation>,
}

impl CallFinder<'_, '_, '_> {
    fn inspect(&mut self, expr: &Expr) {
        match classify_expr(expr) {
            ExprKind::Lambda => {
                // Parameter defaults evaluate immediately inside the transaction;
                // deliberately skip `lam.body` because it runs only when called.
                if let Expr::Lambda(lam) = expr {
                    visit_defaults(lam.parameters.as_deref(), |d| {
                        find_calls(
                            self.source,
                            self.targets,
                            d,
                            self.scope,
                            self.in_tx,
                            self.out,
                        );
                    });
                }
            }
            ExprKind::Comprehension => {
                if let Some((gens, key, value)) = as_comprehension(expr) {
                    self.walk_comp(gens, key.into_iter().chain([value]));
                }
            }
            ExprKind::Call => {
                if let Expr::Call(call) = expr {
                    self.check_call(call);
                }
            }
            ExprKind::Name
            | ExprKind::Named
            | ExprKind::BoolOp
            | ExprKind::If
            | ExprKind::Container => {}
            ExprKind::Leaf => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FindingKind {
    Definite(Option<String>),
    UnanalyzableExternal,
    UnanalyzableRebound,
    UnanalyzableReboundTx,
}

impl CallFinder<'_, '_, '_> {
    fn walk_comp<'a>(
        &mut self,
        generators: &'a [Comprehension],
        elts: impl IntoIterator<Item = &'a Expr>,
    ) {
        let mut inner = self.scope.clone();
        for gen in generators {
            find_calls(
                self.source,
                self.targets,
                &gen.iter,
                &inner,
                self.in_tx,
                self.out,
            );
            hide_target(&gen.target, &mut inner);
            for cond in &gen.ifs {
                find_calls(
                    self.source,
                    self.targets,
                    cond,
                    &inner,
                    self.in_tx,
                    self.out,
                );
            }
        }
        for elt in elts {
            find_calls(self.source, self.targets, elt, &inner, self.in_tx, self.out);
        }
    }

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
                    let kind = if self.in_tx == TxState::Definite {
                        FindingKind::Definite(task)
                    } else {
                        FindingKind::UnanalyzableReboundTx
                    };
                    self.out.push((line, "send_task", kind));
                }
                Some(Binding::Uncertain(u)) if u.celery_app || u.celery_module || u.external => {
                    self.out
                        .push((line, "send_task", FindingKind::UnanalyzableRebound));
                }
                Some(b) if b.is_external() => {
                    self.out
                        .push((line, "send_task", FindingKind::UnanalyzableExternal));
                }
                _ => {}
            }
            return;
        }
        if let Some(task) = task_target(&attr.value, self.scope, self.targets) {
            let kind = if self.in_tx == TxState::Definite {
                FindingKind::Definite(Some(task))
            } else {
                FindingKind::UnanalyzableReboundTx
            };
            self.out.push((line, static_method, kind));
        } else if matches!(
            &receiver,
            Some(Binding::Uncertain(u))
                if u.task
                    || u.external
                    || uncertain_matches_pair(u, |p| self.targets.publishers.contains(p))
        ) {
            self.out
                .push((line, static_method, FindingKind::UnanalyzableRebound));
        } else if receiver.is_some_and(|b| b.is_external()) {
            self.out
                .push((line, static_method, FindingKind::UnanalyzableExternal));
        }
    }
}
