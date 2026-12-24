/// A syntactic per-item invocation. Resolution and reachability belong to the
/// prepared canonical graph, not this parser-owned occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerItemCall {
    pub offset: u32,
    pub line: u32,
    pub callee: String,
    pub caller_id: Option<CallableId>,
    pub construct: String,
    pub is_callback: bool,
    pub capped_cursor_page_read: bool,
    pub keyset_page_read: bool,
    pub bounded_batch: bool,
    /// The function is chosen at runtime, so no call site can name it.
    pub dynamic_dispatch: bool,
}

include!("extract_receiver_dispatch.rs");
include!("extract_dynamic_dispatch.rs");

struct PerItemRange {
    span: oxc_span::Span,
    construct: String,
    guard: Option<Vec<(usize, String)>>,
}

impl ImportCollector {
    fn record_per_item_range(
        &mut self,
        span: oxc_span::Span,
        caller_id: Option<CallableId>,
        construct: &str,
    ) {
        if self.collect_per_item_calls {
            self.per_item_ranges
                .entry(caller_id)
                .or_default()
                .push(PerItemRange {
                    span,
                    construct: construct.to_string(),
                    guard: None,
                });
        }
    }

    fn record_per_item_invocations(&mut self, before: usize) {
        if !self.collect_per_item_calls {
            return;
        }
        for call in &self.function_calls[before..] {
            if call.is_callback {
                continue;
            }
            if let Some(range) = self
                .per_item_ranges
                .get(&call.caller_id)
                .into_iter()
                .flatten()
                .rev()
                .find(|range| range.span.start <= call.offset && call.offset < range.span.end)
            {
                self.per_item_calls.push(PerItemCall {
                    offset: call.offset,
                    line: call.line,
                    callee: call.callee.clone(),
                    caller_id: call.caller_id,
                    construct: range.construct.clone(),
                    is_callback: false,
                    keyset_page_read: false,
                    bounded_batch: false,
                    capped_cursor_page_read: self.capped_cursor_calls.contains(&call.offset),
                    dynamic_dispatch: false,
                });
            }
        }
    }

    fn record_iteration_callback(&mut self, call: &CallExpression<'_>, array: bool) -> Option<(u32, String)> {
        let callee = simple_callee_name(&call.callee)?;
        let (_, method) = callee.rsplit_once('.')?;
        if !matches!(
            method,
            "map" | "flatMap" | "forEach" | "filter" | "some" | "every" | "reduce" | "find"
        ) {
            return None;
        }
        let callback = crate::syntax_helpers::unwrap_ts_wrappers(
            call.arguments.first().and_then(Argument::as_expression)?,
        );
        if let Expression::FunctionExpression(function) = callback {
            if let Some(arg) = call.arguments.get(1).and_then(Argument::as_expression).filter(|_| method != "reduce") {
                let arg = crate::syntax_helpers::unwrap_ts_wrappers(arg);
                if !matches!(arg, Expression::ThisExpression(_)) {
                    let (target, instance) = match arg {
                        Expression::NewExpression(new) => (&new.callee, true),
                        other => (other, false),
                    };
                    let binding = simple_callee_name(target)
                        .filter(|_| array)
                        .and_then(|name| Some((self.callee_binding_scope(&name)?, name)));
                    self.receiver_dispatch.callbacks.insert(
                        CallableId(function.span.start), IterationReceiver { binding, instance },
                    );
                }
            }
        }
        let bounded = self.closed_callback(call, callback);
        let construct = format!("{method} callback");
        match callback {
            Expression::ArrowFunctionExpression(function) => self.record_iteration_range(
                function.span,
                CallableId(function.span.start),
                &construct,
                bounded,
            ),
            Expression::FunctionExpression(function) => self.record_iteration_range(
                function.span,
                CallableId(function.span.start),
                &construct,
                bounded,
            ),
            _ => {
                if let (None, Some(target)) = (bounded.as_ref(), dynamic_dispatch_callee(callback)) {
                    if self.collect_per_item_calls {
                        let owner = self.current_function_id();
                        let offset = callback.span().start;
                        self.push_dynamic_dispatch(target, offset, owner, construct.clone(), true);
                    }
                }
                let name = simple_callee_name(callback)?;
                // Repository/imported callback transitions belong in the same
                // canonical call collection; arbitrary values remain unknown.
                let identity = self.call_target_identity(&name);
                {
                    // Existing argument transitions already record repository functions.
                    // Imported/global/unknown named iteration callbacks must have the
                    // same graph identity regardless of optional per-item demand.
                    if identity != CallTargetIdentity::RepositoryFunction {
                        self.function_calls.push(FunctionCall {
                            caller: self.current_function(),
                            caller_id: self.current_function_id(),
                            syntactic_caller: self.current_syntactic_caller(),
                            callee: name.clone(),
                            line: 0,
                            offset: callback.span().start,
                            is_callback: true,
                            invocation: InvocationKind::Callback,
                            target_identity: identity,
                            callee_binding_scope: self.callee_binding_scope(&name),
                            static_arg: None,
                        });
                    }
                    if self.collect_per_item_calls && bounded.is_none() {
                        self.per_item_calls.push(PerItemCall {
                            offset: callback.span().start,
                            line: import_line_at(&self.line_starts, callback.span().start as usize),
                            callee: name.clone(),
                            caller_id: self.current_function_id(),
                            construct,
                            is_callback: true,
                            keyset_page_read: false,
                            bounded_batch: false,
                            capped_cursor_page_read: false,
                            dynamic_dispatch: false,
                        });
                    }
                }
                return Some((callback.span().start, name));
            }
        }
        None
    }
}

fn visit_call_expression_per_item(collector: &mut ImportCollector, call: &CallExpression<'_>) {
    collector.note_array_receiver(call);
    collector.record_value_call(call);
    // A callback may mutate its source, but the method was already selected.
    let array = collector.has_array_receiver(call);
    collector.invalidate_bounded_call(call);
    let iteration = collector.record_iteration_callback(call, array);
    let before = collector.function_calls.len();
    with_conditional_execution(collector, call_has_execution_guard(call), |collector| {
        visit_call_expression_with_imports(collector, call);
    });
    if let Some((offset, name)) = iteration {
        // Generic repository argument transitions predate precise callback
        // positions. Preserve this actual use offset for canonical alias/TDZ
        // resolution without adding a competing binding resolver.
        for transition in &mut collector.function_calls[before..] {
            if transition.is_callback && transition.callee == name {
                transition.offset = offset;
            }
        }
    }
    collector.record_per_item_invocations(before);
    collector.record_dynamic_dispatch(&call.callee, call.span.start);
    walk_call_with_execution(collector, call);
}
