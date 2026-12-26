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
    /// `const` values that the value flow reads as unknown, plus `let` and
    /// `var` bindings that start as plain data and may be reassigned later. A
    /// literal member of a table is a `Scalar` here, so it is no possible
    /// function, and `new X()` is a `Call`.
    pub known_values: FxHashMap<usize, FxHashMap<String, ValueExpression>>,
    /// The module that each `require(..)` loads, by the place of the call.
    pub required: FxHashMap<(u32, u32), String>,
    /// The module of each `import name = require(..)`, by name.
    pub import_equals: FxHashMap<String, String>,
    /// Keys of `Object.{assign,defineProperty,defineProperties}` and
    /// `Reflect.{set,defineProperty}` calls that may store a non-data value
    /// (`None` means any key). An empty list means only plain data was written.
    pub mutator_writes: FxHashMap<(u32, u32), Vec<Option<String>>>,
    /// `.split()` / `.match()` calls whose receiver is proven to be a string.
    pub string_list_calls: FxHashSet<(u32, u32)>,
    /// Offsets of writes that put no function on their target: plain-data or
    /// compound assignments and update expressions (by start), and plain-data
    /// `Object.assign` calls (by end).
    pub data_writes: FxHashSet<u32>,
    /// Parameters that the value flow leaves out, by scope and name. A rest
    /// parameter has its function and the place of its first argument.
    pub other_parameters: FxHashMap<usize, FxHashMap<String, Option<(CallableId, usize)>>>,
    /// Property paths bound by `for (const { a: { b } } of items)`. `None`
    /// marks a destructured binding that cannot be followed (rest, computed
    /// key, or default).
    pub loop_paths: FxHashMap<usize, FxHashMap<String, Option<Vec<String>>>>,
    /// Inline array literals with known element values on iterator calls.
    pub array_receivers: FxHashMap<(u32, u32), ValueExpression>,
}

#[derive(Default)]
struct TableCallState {
    facts: PerItemTableCalls,
    /// `const load = table[key]`.
    aliases: FxHashMap<usize, FxHashMap<String, ValueExpression>>,
    /// `const method = on ? "add" : "remove"`.
    keys: FxHashMap<usize, FxHashMap<String, Vec<String>>>,
    /// Bindings with an array type or literal. The bounded facts forget an
    /// array that a callback may change, but it stays an array.
    arrays: FxHashMap<usize, FxHashSet<String>>,
    /// Bindings proven to hold a string (type annotation or `const` init).
    strings: FxHashMap<usize, FxHashSet<String>>,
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
            self.record_string_binding(
                &declarator.id,
                annotation,
                constant,
                declarator.init.as_ref(),
            );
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
            if !constant {
                if let Some(callee) = self.table_callee(init) {
                    self.table_calls
                        .aliases
                        .entry(scope)
                        .or_default()
                        .insert(name.to_string(), callee);
                } else {
                    self.record_table_plain_value(scope, name, init);
                }
                continue;
            }
            if self.record_table_const_value(scope, name, init) {
                continue;
            } else if let Some(keys) = self.literal_keys(init) {
                self.table_calls
                    .keys
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string(), keys);
            } else if let Some(callee) = self.table_callee(init) {
                self.table_calls
                    .aliases
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string(), callee);
            } else {
                self.record_table_plain_value(scope, name, init);
            }
        }
    }

    fn record_table_call(&mut self, call: &CallExpression<'_>) {
        if !self.collects_table_calls() {
            return;
        }
        self.record_table_require(call);
        self.record_table_string_call(call);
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
                    self.table_calls
                        .arrays
                        .get(&scope)
                        .is_some_and(|names| names.contains(name))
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
}
