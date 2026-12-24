/// `table[key](item)` picks its function at runtime, so no call site names it.
/// Only the callee itself counts: `rows[index].trim()` names its method.
fn dynamic_dispatch_callee(expr: &Expression<'_>) -> Option<String> {
    let Expression::ComputedMemberExpression(member) =
        crate::syntax_helpers::unwrap_ts_wrappers(expr)
    else {
        return None;
    };
    let key = crate::syntax_helpers::unwrap_ts_wrappers(&member.expression);
    match key {
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) => return None,
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => return None,
        _ => {}
    }
    let key = simple_callee_name(key);
    let object = simple_callee_name(&member.object);
    // Built-in tables cannot hold a configured sink.
    if matches!(object.as_deref(), Some("console" | "Math"))
        || key.as_deref().is_some_and(|key| key.starts_with("Symbol."))
    {
        return None;
    }
    Some(format!(
        "{}[{}]",
        object.as_deref().unwrap_or("<expression>"),
        key.as_deref().unwrap_or("<computed>")
    ))
}

impl ImportCollector {
    /// Record a runtime-chosen function used inside a per-item range.
    fn record_dynamic_dispatch(&mut self, expr: &Expression<'_>, offset: u32) {
        if !self.collect_per_item_calls {
            return;
        }
        let Some(callee) = dynamic_dispatch_callee(expr) else {
            return;
        };
        let caller_id = self.current_function_id();
        let Some(construct) = self
            .per_item_ranges
            .get(&caller_id)
            .into_iter()
            .flatten()
            .rev()
            .find(|range| range.span.start <= offset && offset < range.span.end)
            .map(|range| range.construct.clone())
        else {
            return;
        };
        self.push_dynamic_dispatch(callee, offset, caller_id, construct, false);
    }

    fn push_dynamic_dispatch(
        &mut self,
        callee: String,
        offset: u32,
        caller_id: Option<CallableId>,
        construct: String,
        is_callback: bool,
    ) {
        self.per_item_calls.push(PerItemCall {
            offset,
            line: import_line_at(&self.line_starts, offset as usize),
            callee,
            caller_id,
            construct,
            is_callback,
            capped_cursor_page_read: self.capped_cursor_calls.contains(&offset),
            keyset_page_read: false,
            bounded_batch: false,
            dynamic_dispatch: true,
        });
    }
}
