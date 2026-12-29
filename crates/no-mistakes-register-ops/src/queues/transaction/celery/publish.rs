use super::bindings::{resolve_expr, task_target, Binding};
use super::calls::{CallFinder, FindingKind};
use super::scope::{uncertain_matches_pair, TxState};
use no_mistakes_dynamodb_engine::python::syntax::{line_number, pos_or_kwarg, str_literal};
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;

impl CallFinder<'_, '_, '_> {
    pub(super) fn check_call(&mut self, call: &ExprCall) {
        let line = || line_number(self.source, call.range().start().to_u32());
        let Expr::Attribute(attr) = call.func.as_ref() else {
            match resolve_expr(&call.func, self.scope) {
                Some(Binding::Helper(helper)) if helper.generator => {}
                Some(Binding::Helper(helper)) => self.record_helper(
                    call,
                    line(),
                    helper,
                    (self.in_tx == TxState::Uncertain)
                        .then_some(FindingKind::UnanalyzableReboundTx),
                ),
                Some(Binding::Uncertain(u)) => {
                    for helper in u.helpers.into_iter().filter(|h| !h.generator) {
                        self.record_helper(
                            call,
                            line(),
                            helper,
                            Some(FindingKind::UnanalyzableHelper),
                        );
                    }
                }
                _ if !self.out.closures.is_empty() => {
                    if let Expr::Name(name) = call.func.as_ref() {
                        self.out.closures.push(super::helpers::ClosureCall {
                            start: call.start().to_u32(),
                            offset: call.start().to_u32(),
                            scope: Default::default(),
                            action: super::helpers::Action::Unknown(name.id.to_string(), line()),
                        });
                    }
                }
                _ => {}
            }
            return;
        };
        let static_method = match attr.attr.as_str() {
            "send_task" => "send_task",
            "delay" => "delay",
            "retry" => "retry",
            "apply_async" => "apply_async",
            _ => return,
        };
        if !(self.targets.publishers.contains(&("celery", static_method))
            || static_method == "retry"
                && self.targets.publishers.contains(&("celery", "apply_async")))
        {
            return;
        }
        // A preceding closure can mutate this receiver. Evaluate the publish
        // against the frame after that closure has run.
        let offset = call.start().to_u32();
        if !self.out.closures.is_empty() {
            self.out.closures.push(super::helpers::ClosureCall {
                start: offset,
                offset,
                scope: self.scope.clone(),
                action: super::helpers::Action::Publish(Box::new(call.clone()), None),
            });
            return;
        }
        let receiver = resolve_expr(&attr.value, self.scope);
        if matches!(&receiver, Some(Binding::Uncertain(u)) if u.dynamic_bind) {
            self.out
                .findings
                .push((line(), static_method, FindingKind::UnanalyzableBind));
            return;
        }
        if matches!(&receiver, Some(Binding::Uncertain(u)) if u.mutable_global) {
            self.out
                .findings
                .push((line(), static_method, FindingKind::UnanalyzableGlobal));
            return;
        }
        if matches!(receiver, Some(Binding::Argument))
            || (self.out.summarizing && matches!(receiver, Some(Binding::ModuleArgument)))
            || (self.out.summarizing
                && matches!(&receiver, Some(Binding::Uncertain(u)) if u.module_argument))
        {
            self.out
                .findings
                .push((line(), static_method, FindingKind::UnanalyzableArgument));
            return;
        }
        if static_method == "retry"
            && !matches!(receiver, Some(Binding::BoundTask(_)))
            && !matches!(&receiver, Some(Binding::Uncertain(u)) if u.bound_task)
        {
            return;
        }
        let line = line();
        if static_method == "send_task" {
            match receiver {
                Some(Binding::CeleryApp) => {
                    let task = pos_or_kwarg(call, 0, "name").and_then(str_literal);
                    let kind = if self.in_tx == TxState::Definite {
                        FindingKind::Definite(task)
                    } else {
                        FindingKind::UnanalyzableReboundTx
                    };
                    self.out.findings.push((line, "send_task", kind));
                }
                Some(Binding::Uncertain(u)) if u.celery_app || u.celery_module || u.external => {
                    self.out
                        .findings
                        .push((line, "send_task", FindingKind::UnanalyzableRebound));
                }
                Some(b) if b.is_external() => {
                    self.out
                        .findings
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
            self.out.findings.push((line, static_method, kind));
        } else if matches!(
            &receiver,
            Some(Binding::Uncertain(u))
                if u.task
                    || u.external
                    || uncertain_matches_pair(u, |p| self.targets.publishers.contains(p))
        ) {
            self.out
                .findings
                .push((line, static_method, FindingKind::UnanalyzableRebound));
        } else if receiver.is_some_and(|b| b.is_external()) {
            self.out
                .findings
                .push((line, static_method, FindingKind::UnanalyzableExternal));
        }
    }

    pub(super) fn record_helper(
        &mut self,
        call: &ExprCall,
        line: usize,
        helper: super::bindings::Helper,
        uncertain: Option<FindingKind>,
    ) {
        if !helper.nested && self.out.initializing.is_none() && self.out.closures.is_empty() {
            self.out.helpers.push((line, helper.id, uncertain));
            return;
        }
        // The expression visitor sees a call before its arguments. Apply
        // their assignments here, without including later sibling expressions.
        let mut scope = self.scope.clone();
        for arg in std::iter::once(call.func.as_ref())
            .chain(call.arguments.args.iter())
            .chain(call.arguments.keywords.iter().map(|kw| &kw.value))
        {
            no_mistakes_dynamodb_engine::python::scope_flow::apply_walrus(
                arg,
                &mut scope,
                false,
                resolve_expr,
            );
        }
        // A module helper summary assumes imports and assignments have
        // finished. During initialization verify that assumption at the call.
        if !helper.nested {
            if let Some(final_scope) = &self.out.initializing {
                if final_scope.as_ref() != &scope {
                    self.out
                        .findings
                        .push((line, "", FindingKind::UnanalyzableInitialization));
                    return;
                }
            }
        }
        self.out.closures.push(super::helpers::ClosureCall {
            start: call.start().to_u32(),
            offset: call.end().to_u32(),
            action: super::helpers::Action::Invoke {
                name: call.func.as_name_expr().map(|name| name.id.to_string()),
                line,
                id: helper.id,
                uncertain,
            },
            scope,
        });
    }
}
