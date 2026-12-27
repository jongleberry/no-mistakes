use super::bindings::{self as b, resolve_expr, Binding, Scope};
use super::scope::{CeleryUncertain, TxState};
use super::walk::Walker;
use no_mistakes_dynamodb_engine::python::{
    scope_flow::bind_params,
    syntax::{bool_literal, kwarg, str_literal},
};
use ruff_python_ast::{Decorator, Expr, StmtFunctionDef};
use ruff_text_size::Ranged;

fn helper_id(node: &StmtFunctionDef) -> Option<u32> {
    (node.decorator_list.is_empty() && !node.is_async).then(|| node.start().to_u32())
}

fn task_decorator_binding(
    decorators: &[Decorator],
    fn_name: &str,
    scope: &Scope,
) -> (Option<Binding>, Option<bool>) {
    let (mut unanalyzable, mut uncertain) = (false, false);
    let mut possible_bind = false;
    for dec in decorators {
        let (target, exp) = match &dec.expression {
            Expr::Call(c) => (c.func.as_ref(), kwarg(c, "name").and_then(str_literal)),
            other => (other, None),
        };
        let bound = match &dec.expression {
            Expr::Call(c) => match kwarg(c, "bind") {
                Some(value) => bool_literal(value),
                None if c.arguments.keywords.iter().any(|kw| kw.arg.is_none()) => None,
                None => Some(false),
            },
            _ => Some(false),
        };
        let task = |e: Option<String>| {
            (
                Some(Binding::Task(e.unwrap_or_else(|| fn_name.to_owned()))),
                bound,
            )
        };
        match target {
            Expr::Name(n) => match scope.get(n.id.as_str()) {
                Some(Binding::SharedTask) => return task(exp),
                Some(Binding::ExternalSharedTask) => unanalyzable = true,
                Some(binding) if bound != Some(false) && binding.is_external() => {
                    unanalyzable = true;
                }
                Some(Binding::Uncertain(u)) if u.shared_task || u.external => uncertain = true,
                _ => continue,
            },
            Expr::Attribute(a) => match (resolve_expr(&a.value, scope), a.attr.as_str()) {
                (Some(Binding::CeleryApp), "task")
                | (Some(Binding::CeleryModule), "task" | "shared_task") => return task(exp),
                (Some(Binding::Uncertain(u)), "task" | "shared_task")
                    if u.celery_app || u.celery_module || u.external =>
                {
                    uncertain = true;
                }
                (Some(b), "task" | "shared_task") if b.is_external() => unanalyzable = true,
                _ => continue,
            },
            _ => continue,
        }
        // Only a potential Celery decorator can affect the receiver.
        possible_bind |= bound != Some(false);
    }
    let binding = if uncertain {
        Some(Binding::Uncertain(CeleryUncertain {
            task: true,
            ..Default::default()
        }))
    } else {
        unanalyzable.then_some(Binding::External)
    };
    (binding, (!possible_bind).then_some(false))
}

impl Walker<'_, '_> {
    pub(super) fn visit_function(
        &mut self,
        node: &ruff_python_ast::StmtFunctionDef,
        scope: &mut Scope,
        in_tx: TxState,
    ) {
        let (task_binding, bound) = task_decorator_binding(&node.decorator_list, &node.name, scope);
        for dec in &node.decorator_list {
            self.eval_expr(&dec.expression, scope, in_tx, false);
        }
        for d in node
            .parameters
            .iter_non_variadic_params()
            .filter_map(|p| p.default.as_deref())
        {
            self.eval_expr(d, scope, in_tx, false);
        }
        let helper = helper_id(node);
        if let Some(id) = helper.filter(|_| self.in_function && !self.collect_only) {
            self.effects
                .nested
                .insert(id, (self.effects.current, std::rc::Rc::new(node.clone())));
        }
        // A module helper needs a summary even when defined inside atomic.
        // Only an invocation should bring those effects into the transaction.
        let module_helper = !self.in_function && helper.is_some();
        if !self.collect_only && (!in_tx.is_active() || module_helper) {
            let tx = node.decorator_list.iter().fold(TxState::None, |acc, d| {
                acc.enter(b::tx_boundary_state(&d.expression, scope, self.targets))
            });
            let mut inner = if self.in_function {
                scope.clone()
            } else {
                self.module_scope.as_ref().clone()
            };
            let parameter = if helper.is_some() && !self.in_function {
                Binding::ModuleArgument
            } else {
                Binding::Local
            };
            bind_params(&node.parameters, &mut inner, parameter);
            if let (Some(task), Some(param)) = (
                &task_binding,
                node.parameters
                    .posonlyargs
                    .first()
                    .or_else(|| node.parameters.args.first()),
            ) {
                match (task, bound) {
                    (Binding::Task(name), Some(true)) => {
                        inner.insert(param.name().to_string(), Binding::BoundTask(name.clone()));
                    }
                    (_, Some(false)) => {}
                    _ => {
                        inner.insert(
                            param.name().to_string(),
                            Binding::Uncertain(CeleryUncertain {
                                task: true,
                                bound_task: true,
                                dynamic_bind: true,
                                ..Default::default()
                            }),
                        );
                    }
                }
            }
            let enclosing = std::mem::replace(
                &mut self.effects.current,
                helper.filter(|_| !self.in_function),
            );
            let prev_fn = self.in_function;
            let (prev_loop, prev_try) =
                (self.loop_exits.take(), std::mem::take(&mut self.try_states));
            self.in_function = true;
            self.stmts(&node.body, &mut inner, tx);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
            self.in_function = prev_fn;
            self.effects.current = enclosing;
        }
        scope.remove(node.name.as_str());
        if let Some(binding) = task_binding.or_else(|| {
            helper.map(|id| {
                Binding::Helper(b::Helper {
                    id,
                    nested: self.in_function,
                    generator: super::generators::yields(&node.body),
                })
            })
        }) {
            scope.insert(node.name.to_string(), binding);
        }
    }
}
