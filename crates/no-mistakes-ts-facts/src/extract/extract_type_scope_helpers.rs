impl ImportCollector {
    fn push_type_symbol_reference(&mut self, name: String) {
        if !self.collect_symbol_references {
            return;
        }
        let binding = name
            .split_once('.')
            .map_or(name.as_str(), |(binding, _)| binding);
        if self.type_parameter_shadows(binding) {
            return;
        }
        let name = if self.type_binding_shadows(binding) {
            let Some(name) = self.scoped_type_binding_reference(&name, binding) else {
                return;
            };
            name
        } else {
            name
        };
        self.erased_references.push(self.symbol_references.len());
        self.symbol_references.push(FunctionCall {
            caller: self.current_function(),
            caller_id: self.current_function_id(),
            syntactic_caller: self.current_syntactic_caller(),
            callee: name,
            line: 0,
            offset: 0,
            is_callback: false,
            invocation: InvocationKind::Call,
            target_identity: CallTargetIdentity::Unknown,
            // Type bindings were resolved above. Only value uses such as
            // `typeof Item` take their scope from the value binding stack.
            callee_binding_scope: None,
            static_arg: None,
        });
    }

    fn scoped_type_binding_reference(&self, name: &str, binding: &str) -> Option<String> {
        let Some(current) = self.current_function() else {
            if self
                .type_local_stack
                .last()
                .is_some_and(|scope| scope.contains(binding))
            {
                return None;
            }
            return Some(name.to_string());
        };
        let nested = format!("{current}/{binding}");
        if self.known_function_scopes.contains(&nested) {
            return Some(
                name.strip_prefix(binding)
                    .map_or(nested.clone(), |suffix| format!("{nested}{suffix}")),
            );
        }
        if self
            .type_local_stack
            .last()
            .is_some_and(|scope| scope.contains(binding))
        {
            return None;
        }
        Some(name.to_string())
    }

    fn add_type_parameter_names(&mut self, params: Option<&TSTypeParameterDeclaration<'_>>) {
        let Some(params) = params else { return };
        if self.type_local_stack.is_empty() {
            self.type_local_stack.push(fx_set());
        }
        if self.type_parameter_stack.is_empty() {
            self.type_parameter_stack.push(fx_set());
        }
        for param in &params.params {
            if let Some(scope) = self.type_parameter_stack.last_mut() {
                scope.insert(param.name.name.to_string());
            }
            if let Some(scope) = self.type_local_stack.last_mut() {
                scope.insert(param.name.name.to_string());
            }
        }
    }

    fn type_parameter_shadows(&self, name: &str) -> bool {
        self.type_parameter_stack
            .iter()
            .rev()
            .any(|scope| scope.contains(name))
    }

    fn type_binding_shadows(&self, name: &str) -> bool {
        self.type_local_stack
            .iter()
            .rev()
            .any(|scope| scope.contains(name))
    }
}

fn record_statement_type_binding(collector: &mut ImportCollector, statement: &Statement<'_>) {
    let name = match statement {
        Statement::ClassDeclaration(declaration) => {
            declaration.id.as_ref().map(|id| id.name.as_str())
        }
        Statement::TSTypeAliasDeclaration(declaration) => Some(declaration.id.name.as_str()),
        Statement::TSInterfaceDeclaration(declaration) => Some(declaration.id.name.as_str()),
        Statement::TSEnumDeclaration(declaration) => Some(declaration.id.name.as_str()),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(declaration) => {
                declaration.id.as_ref().map(|id| id.name.as_str())
            }
            Declaration::TSTypeAliasDeclaration(declaration) => Some(declaration.id.name.as_str()),
            Declaration::TSInterfaceDeclaration(declaration) => Some(declaration.id.name.as_str()),
            Declaration::TSEnumDeclaration(declaration) => Some(declaration.id.name.as_str()),
            _ => None,
        },
        _ => None,
    };
    if let Some(name) = name {
        collector.add_type_binding_name(name);
    }
}

fn visit_ts_type_reference_without_name_walk(
    collector: &mut ImportCollector,
    reference: &TSTypeReference<'_>,
) {
    if let Some(name) = type_reference_name(reference) {
        collector.push_type_symbol_reference(name);
    }
    if let Some(type_arguments) = &reference.type_arguments {
        collector.visit_ts_type_parameter_instantiation(type_arguments);
    }
}

fn visit_ts_type_parameter_without_name_walk(
    collector: &mut ImportCollector,
    parameter: &TSTypeParameter<'_>,
) {
    collector.add_type_binding_name(parameter.name.name.as_str());
    if let Some(constraint) = &parameter.constraint {
        collector.visit_ts_type(constraint);
    }
    if let Some(default) = &parameter.default {
        collector.visit_ts_type(default);
    }
}

/// A dotted name that is not a plain type reference: `extends ns.Props`,
/// `implements ns.Props`, `typeof ns.price` and `import price = ns.price`.
fn visit_ts_qualified_name_with_reference(
    collector: &mut ImportCollector,
    qualified: &TSQualifiedName<'_>,
) {
    if let Some(name) = ts_qualified_name_name(qualified) {
        collector.push_qualified_reference(name, qualified.span, qualified.left.span());
    }
    walk::walk_ts_qualified_name(collector, qualified);
}

/// `(typeof ns)['price']` reads one member, as `typeof ns.price` does.
fn visit_ts_indexed_access_type_with_reference(
    collector: &mut ImportCollector,
    access: &oxc_ast::ast::TSIndexedAccessType<'_>,
) {
    use oxc_ast::ast::{TSLiteral, TSType};
    let mut object = &access.object_type;
    while let TSType::TSParenthesizedType(inner) = object {
        object = &inner.type_annotation;
    }
    if let (TSType::TSTypeQuery(query), TSType::TSLiteralType(index)) = (object, &access.index_type)
    {
        let name = query.expr_name.as_ts_type_name().and_then(ts_type_name_name);
        if let (Some(name), TSLiteral::StringLiteral(member)) = (name, &index.literal) {
            let name = format!("{name}.{}", crate::ast::js_literal(member));
            collector.walk_as_type_names(|collector| {
                collector.push_qualified_reference(name, access.span, query.expr_name.span());
            });
        }
    }
    walk::walk_ts_indexed_access_type(collector, access);
}

// A generic assertion owns its type parameters independently of both the
// wrapped function and any other assertions around it.
fn with_wrapper_type_scope(collector: &mut ImportCollector, visit: impl FnOnce(&mut ImportCollector)) {
    push_top_level_type_scope(collector);
    visit(collector);
    pop_top_level_type_scope(collector);
}
