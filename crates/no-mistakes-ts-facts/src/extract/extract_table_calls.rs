/// A per-item call whose function a key picks at run time, so no call site
/// names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerItemTableCall {
    pub call: PerItemCall,
    /// The function that holds the call, when it has a name.
    pub caller: Option<String>,
    /// `OpaqueMember` picks from a table; `Either` keeps every other arm.
    pub callee: ValueExpression,
    /// An argument of a method that only shares its name with an array method.
    pub possible_data: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PerItemTableCalls {
    pub calls: Vec<PerItemTableCall>,
    /// Getters of `const` object literals: reading the key runs them.
    pub getters: Vec<CallableId>,
    /// `const` values that the value flow reads as unknown. A literal member of
    /// a table is a `Scalar` here, so it is no possible function, and `new X()`
    /// is a `Call`.
    pub known_values: FxHashMap<(usize, String), ValueExpression>,
    /// The module that each `require(..)` loads, by the place of the call.
    pub required: FxHashMap<(u32, u32), String>,
    /// The module of each `import name = require(..)`, by name.
    pub import_equals: FxHashMap<String, String>,
    /// Sorted exported type, interface, and enum names (skipped in namespace tables).
    pub exported_types: Vec<String>,
    /// Where an assignment writes data that holds no function.
    pub data_writes: FxHashSet<u32>,
    /// Parameters that the value flow leaves out, by scope and name. A rest
    /// parameter has its function and the place of its first argument.
    pub other_parameters: FxHashMap<(usize, String), Option<(CallableId, usize)>>,
}

#[derive(Default)]
struct TableCallState {
    facts: PerItemTableCalls,
    /// `const load = table[key]`.
    aliases: FxHashMap<(usize, String), ValueExpression>,
    /// `const method = on ? "add" : "remove"`.
    keys: FxHashMap<(usize, String), Vec<String>>,
    /// Bindings with an array type or literal. The bounded facts forget an
    /// array that a callback may change, but it stays an array.
    arrays: FxHashSet<(usize, String)>,
}

impl ImportCollector {
    fn collects_table_calls(&self) -> bool {
        self.collect_per_item_calls && self.collect_value_flow
    }

    fn record_table_declarations(&mut self, declaration: &VariableDeclaration<'_>) {
        if !self.collects_table_calls() {
            return;
        }
        let constant = declaration.kind == VariableDeclarationKind::Const;
        for declarator in &declaration.declarations {
            let literal = constant && declarator.init.as_ref().is_some_and(bounded_array_literal);
            let annotation = declarator.type_annotation.as_deref();
            self.record_array_binding(&declarator.id, annotation, literal);
            let Some(init) = declarator.init.as_ref() else {
                continue;
            };
            if let BindingPattern::ObjectPattern(object) = &declarator.id {
                self.record_table_destructured(object, init);
                continue;
            }
            let Some(name) = binding_identifier_name(&declarator.id) else {
                continue;
            };
            let Some(scope) = self.callee_binding_scope(name) else {
                continue;
            };
            let binding = (scope, name.to_string());
            if !constant {
                if let Some(callee) = self.table_callee(init) {
                    self.table_calls.aliases.insert(binding, callee);
                }
                continue;
            }
            if let Expression::NewExpression(new) = crate::syntax_helpers::unwrap_ts_wrappers(init)
            {
                let made = ValueExpression::Call(new.span.start, new.span.end);
                self.table_calls.facts.known_values.insert(binding, made);
            } else if let Some((expression, object)) = self.table_object(init) {
                self.table_calls
                    .facts
                    .getters
                    .extend(object_getters(object));
                let mut value = self.callback_escape_value(expression);
                if mark_literals(object, &mut value) {
                    self.table_calls.facts.known_values.insert(binding, value);
                }
            } else if let Some(keys) = self.literal_keys(init) {
                self.table_calls.keys.insert(binding, keys);
            } else if let Some(callee) = self.table_callee(init) {
                self.table_calls.aliases.insert(binding, callee);
            }
        }
    }

    fn record_table_call(&mut self, call: &CallExpression<'_>) {
        if !self.collects_table_calls() {
            return;
        }
        self.record_table_require(call);
        let caller_id = self.current_function_id();
        let offset = call.span.start;
        let Some(construct) = self
            .per_item_range(caller_id, offset)
            .map(|range| range.construct.clone())
        else {
            return;
        };
        if let Some(callee) = self.table_callee(&call.callee) {
            let label = table_label(&call.callee);
            self.push_table_call((offset, label, construct, false), callee, false);
        }
    }

    /// `ids.map(table[key])` runs the picked function once per item.
    fn record_table_callback(
        &mut self,
        call: &CallExpression<'_>,
        callback: &Expression<'_>,
        construct: &str,
    ) {
        if !self.collects_table_calls() {
            return;
        }
        let (Some(object), Some(callee)) = (iteration_object(call), self.table_callee(callback))
        else {
            return;
        };
        if self.closed_iteration(object).is_some() {
            return;
        }
        // No method that takes data is named `forEach` or `flatMap`.
        let only_functions = matches!(&call.callee, Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "forEach" | "flatMap"));
        let array = match crate::syntax_helpers::unwrap_ts_wrappers(object) {
            Expression::ArrayExpression(_) => true,
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                self.callee_binding_scope(name).is_some_and(|scope| {
                    self.table_calls.arrays.contains(&(scope, name.to_string()))
                })
            }
            _ => false,
        };
        let position = (
            callback.span().start,
            table_label(callback),
            construct.to_string(),
            true,
        );
        self.push_table_call(position, callee, !array && !only_functions);
    }

    fn push_table_call(
        &mut self,
        (offset, label, construct, is_callback): (u32, String, String, bool),
        callee: ValueExpression,
        possible_data: bool,
    ) {
        let call = PerItemCall {
            offset,
            line: import_line_at(&self.line_starts, offset as usize),
            callee: label,
            caller_id: self.current_function_id(),
            construct,
            is_callback,
            capped_cursor_page_read: self.capped_cursor_calls.contains(&offset),
            keyset_page_read: false,
            bounded_batch: false,
        };
        let function = self.current_function();
        self.table_calls.facts.calls.push(PerItemTableCall {
            call,
            caller: function,
            callee,
            possible_data,
        });
    }
}

fn object_getters<'a>(object: &'a ObjectExpression<'a>) -> impl Iterator<Item = CallableId> + 'a {
    object
        .properties
        .iter()
        .filter_map(|property| match property {
            ObjectPropertyKind::MethodProperty(method) if method.kind == ObjectMethodKind::Get => {
                Some(CallableId(method.value.span.start))
            }
            _ => None,
        })
}
