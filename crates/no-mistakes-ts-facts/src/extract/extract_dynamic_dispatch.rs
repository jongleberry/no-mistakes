include!("extract_dispatch_tables.rs");

/// A per-item call that picks its function at runtime, so no call site names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicDispatch {
    pub offset: u32,
    pub line: u32,
    /// `table[key]` as written.
    pub callee: String,
    /// The table, when it is a plain name, and the lexical scope that binds it.
    pub table: Option<String>,
    pub scope: usize,
    /// The function that holds the call, when it has a name.
    pub caller: Option<String>,
    pub construct: String,
    pub capped_cursor_page_read: bool,
}

/// `table[key]`, before it is called.
#[derive(Clone)]
struct DispatchRead {
    callee: String,
    table: Option<String>,
    scope: usize,
}

#[derive(Default)]
struct DispatchCollector {
    facts: DispatchFacts,
    /// `const run = table[key]`, by the scope and name of `run`.
    reads: FxHashMap<(usize, String), DispatchRead>,
}

impl ImportCollector {
    /// Only the callee itself counts: `rows[index].trim()` names its method.
    fn dispatch_read(&self, expr: &Expression<'_>) -> Option<DispatchRead> {
        let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
        if let Expression::LogicalExpression(logical) = expr {
            return self
                .dispatch_read(&logical.left)
                .or_else(|| self.dispatch_read(&logical.right));
        }
        let Expression::ComputedMemberExpression(member) = expr else {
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
        let table = object.clone().filter(|name| !name.contains('.'));
        Some(DispatchRead {
            callee: format!(
                "{}[{}]",
                object.as_deref().unwrap_or("<expression>"),
                key.as_deref().unwrap_or("<computed>")
            ),
            scope: table
                .as_deref()
                .and_then(|name| self.callee_binding_scope(name))
                .unwrap_or(0),
            table,
        })
    }

    /// The function a callee or callback names: `table[key]`, or a constant
    /// that holds one.
    fn dispatched(&self, expr: &Expression<'_>) -> Option<DispatchRead> {
        if let Expression::Identifier(identifier) = crate::syntax_helpers::unwrap_ts_wrappers(expr)
        {
            let name = identifier.name.as_str();
            let scope = self.callee_binding_scope(name)?;
            return self.dispatch.reads.get(&(scope, name.to_string())).cloned();
        }
        self.dispatch_read(expr)
    }

    /// Record a runtime-chosen function called inside a per-item range.
    fn record_dynamic_dispatch(&mut self, expr: &Expression<'_>, offset: u32) {
        if !self.collect_per_item_calls {
            return;
        }
        let Some(read) = self.dispatched(expr) else {
            return;
        };
        let Some(construct) = self
            .per_item_ranges
            .get(&self.current_function_id())
            .into_iter()
            .flatten()
            .rev()
            .find(|range| range.span.start <= offset && offset < range.span.end)
            .map(|range| range.construct.clone())
        else {
            return;
        };
        self.push_dynamic_dispatch(read, offset, construct);
    }

    /// `ids.map(table[key])` calls the chosen function once per item.
    fn record_dispatched_callback(&mut self, callback: &Expression<'_>, construct: &str) {
        if !self.collect_per_item_calls {
            return;
        }
        if let Some(read) = self.dispatched(callback) {
            self.push_dynamic_dispatch(read, callback.span().start, construct.to_string());
        }
    }

    fn push_dynamic_dispatch(&mut self, read: DispatchRead, offset: u32, construct: String) {
        self.dispatch.facts.calls.push(DynamicDispatch {
            offset,
            line: import_line_at(&self.line_starts, offset as usize),
            callee: read.callee,
            table: read.table,
            scope: read.scope,
            caller: self.current_function(),
            construct,
            capped_cursor_page_read: self.capped_cursor_calls.contains(&offset),
        });
    }
}
