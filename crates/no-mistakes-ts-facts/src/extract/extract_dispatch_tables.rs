/// A `const` object literal whose members a computed call can pick from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchTable {
    pub name: String,
    pub scope: usize,
    /// `None` when the literal does not show every member, as with a spread.
    pub members: Option<Vec<DispatchMember>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchMember {
    Function(CallableId),
    /// A function named elsewhere, such as an import.
    Reference(ValueExpression),
    /// A literal, or a method of `console` or `Math`: never a configured sink.
    Inert,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DispatchFacts {
    pub calls: Vec<DynamicDispatch>,
    pub tables: Vec<DispatchTable>,
}

impl ImportCollector {
    fn record_dispatch_declarations(&mut self, declaration: &VariableDeclaration<'_>) {
        if !self.collect_per_item_calls || declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        for declarator in &declaration.declarations {
            let (Some(name), Some(init)) = (
                declarator.id.get_binding_identifier().map(|id| id.name.to_string()),
                declarator.init.as_ref(),
            ) else {
                continue;
            };
            let scope = self.current_lexical_scope_id();
            match crate::syntax_helpers::unwrap_ts_wrappers(init) {
                Expression::ObjectExpression(object) => {
                    let members = self.dispatch_members(object);
                    self.dispatch.facts.tables.push(DispatchTable {
                        name,
                        scope,
                        members,
                    });
                }
                init => {
                    if let Some(read) = self.dispatch_read(init) {
                        self.dispatch.reads.insert((scope, name), read);
                    }
                }
            }
        }
    }

    /// An empty literal is filled somewhere else, so it shows no member.
    fn dispatch_members(&self, object: &ObjectExpression<'_>) -> Option<Vec<DispatchMember>> {
        let members = object
            .properties
            .iter()
            .map(|property| match property {
                ObjectPropertyKind::SpreadProperty(_) => None,
                ObjectPropertyKind::MethodProperty(method) => (!method.key.is_computed()
                    && method.kind == oxc_ast::ast::ObjectMethodKind::Method)
                    .then(|| DispatchMember::Function(CallableId(method.value.span.start))),
                ObjectPropertyKind::ObjectProperty(property) => {
                    (!property.key.is_computed() && !property.key.is_specific_static_name("__proto__"))
                        .then(|| self.dispatch_member(&property.value))
                }
            })
            .collect::<Option<Vec<_>>>()?;
        (!members.is_empty()).then_some(members)
    }

    fn names_builtin(&self, value: &Expression<'_>) -> bool {
        let Some(name) = simple_callee_name(value) else {
            return false;
        };
        let builtin = match name.split_once('.') {
            Some((object, _)) => matches!(object, "console" | "Math" | "JSON"),
            None => matches!(name.as_str(), "String" | "Number" | "Boolean" | "undefined"),
        };
        let binding = name.split('.').next().unwrap_or_default();
        builtin
            && self.callee_binding_scope(binding).is_none()
            && !self.imported_bindings.contains(binding)
            && !self.predeclared_imported_bindings.contains(binding)
    }

    fn dispatch_member(&self, value: &Expression<'_>) -> DispatchMember {
        match crate::syntax_helpers::unwrap_ts_wrappers(value) {
            Expression::ArrowFunctionExpression(arrow) => {
                DispatchMember::Function(CallableId(arrow.span.start))
            }
            Expression::FunctionExpression(function) => {
                DispatchMember::Function(CallableId(function.span.start))
            }
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_) => DispatchMember::Inert,
            value if self.names_builtin(value) => DispatchMember::Inert,
            value => DispatchMember::Reference(self.value_expression(value)),
        }
    }
}
