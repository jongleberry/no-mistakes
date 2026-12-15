impl ImportCollector {
    fn record_key_bound(&self, ty: &oxc_ast::ast::TSType<'_>, init: Option<&Expression<'_>>) -> Option<BoundedValue> {
        if !self.collect_per_item_calls || !self.closed_record(ty) {
            return None;
        }
        // A structural Record annotation does not exclude additional keys
        // copied at runtime, even when every required key is present.
        if let Some(Expression::ObjectExpression(object)) = init.map(crate::syntax_helpers::unwrap_ts_wrappers) {
            if object.properties.iter().any(|property| matches!(property, oxc_ast::ast::ObjectPropertyKind::SpreadProperty(_))) {
                return None;
            }
        }
        Some(BoundedValue::Keys)
    }

    fn record_bounded_array_parameter(&mut self, parameter: &oxc_ast::ast::FormalParameter<'_>) {
        let Some(name) = binding_identifier_name(&parameter.pattern) else {
            return;
        };
        if parameter.type_annotation.as_ref().is_some_and(|annotation| self.bounded_array_type(&annotation.type_annotation))
            && parameter.initializer.as_deref().is_none_or(bounded_array_literal)
        {
            use oxc_ast::ast::TSType;
            let scalar_elements = parameter.type_annotation.as_ref().is_some_and(|annotation|
                // bounded_array_type already ruled out shadowed generic references.
                match array_type_inner(&annotation.type_annotation) {
                    TSType::TSArrayType(array) => Some(&array.element_type),
                    TSType::TSTypeReference(reference) => reference.type_arguments.as_ref()
                        .filter(|args| args.params.len() == 1).map(|args| &args.params[0]),
                    _ => None,
                }.is_some_and(|element| matches!(element, TSType::TSNumberKeyword(_) | TSType::TSStringKeyword(_)
                    | TSType::TSBooleanKeyword(_) | TSType::TSBigIntKeyword(_))));
            self.bounded_domains.values.entry(self.current_lexical_scope_id())
                .or_default().insert(name.to_string(), BoundedValue::Array { scalar_elements });
        }
    }

    fn bounded_array_type(&self, ty: &oxc_ast::ast::TSType<'_>) -> bool {
        use oxc_ast::ast::TSType;
        match array_type_inner(ty) {
            TSType::TSArrayType(_) | TSType::TSTupleType(_) => true,
            TSType::TSTypeReference(reference) => type_reference_name(reference).is_some_and(|name| {
                (reference.type_arguments.is_none() && self.bounded_type_alias(&name, &self.bounded_domains.array_types))
                    || (matches!(name.as_str(), "Array" | "ReadonlyArray")
                    && !self.type_binding_shadows(&name)
                    && !self.type_parameter_shadows(&name)
                    && !self.bounded_domains.imported_array_types.contains(&name))
            }),
            _ => false,
        }
    }

    fn closed_domain_type(&self, ty: &oxc_ast::ast::TSType<'_>) -> bool {
        use oxc_ast::ast::{TSLiteral, TSType, TSTypeQueryExprName};
        match ty {
            TSType::TSLiteralType(literal) => matches!(
                literal.literal,
                TSLiteral::StringLiteral(_) | TSLiteral::NumericLiteral(_)
            ),
            TSType::TSUnionType(union) => {
                !union.types.is_empty() && union.types.iter().all(|ty| self.closed_domain_type(ty))
            }
            TSType::TSParenthesizedType(inner) => self.closed_domain_type(&inner.type_annotation),
            TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => {
                type_reference_name(reference)
                    .is_some_and(|name| self.bounded_type_alias(&name, &self.bounded_domains.types))
            }
            TSType::TSIndexedAccessType(indexed)
                if matches!(indexed.index_type, TSType::TSNumberKeyword(_)) =>
            {
                let TSType::TSTypeQuery(query) = &indexed.object_type else {
                    return false;
                };
                let TSTypeQueryExprName::IdentifierReference(id) = &query.expr_name else {
                    return false;
                };
                matches!(
                    self.bounded_value(id.name.as_str()),
                    Some(BoundedValue::Tuple)
                )
            }
            _ => false,
        }
    }

    fn bounded_type_alias(&self, name: &str, types: &FxHashMap<usize, FxHashSet<String>>) -> bool {
        !self.type_parameter_shadows(name)
            && self.type_local_stack.iter().enumerate().rfind(|(_, locals)| locals.contains(name))
                .and_then(|(depth, _)| self.lexical_scope_ids.get(depth))
                .and_then(|scope| types.get(scope))
                .is_some_and(|names| names.contains(name))
    }

    fn closed_record(&self, ty: &oxc_ast::ast::TSType<'_>) -> bool {
        let oxc_ast::ast::TSType::TSTypeReference(reference) = ty else {
            return false;
        };
        if type_reference_name(reference).as_deref() != Some("Record")
            || self.type_binding_shadows("Record")
            || self.type_parameter_shadows("Record")
            || self.bounded_domains.imported_record
        {
            return false;
        }
        reference
            .type_arguments
            .as_ref()
            .is_some_and(|args| args.params.len() == 2 && self.closed_domain_type(&args.params[0]))
    }

    fn record_bounded_type(&mut self, declaration: &TSTypeAliasDeclaration<'_>) {
        if declaration.type_parameters.is_some() {
            return;
        }
        let scope = self.current_lexical_scope_id();
        let types = if self.bounded_array_type(&declaration.type_annotation) {
            &mut self.bounded_domains.array_types
        } else if self.collect_per_item_calls && self.closed_domain_type(&declaration.type_annotation) {
            &mut self.bounded_domains.types
        } else {
            return;
        };
        types.entry(scope).or_default().insert(declaration.id.name.to_string());
    }

    fn record_bounded_enum(&mut self, declaration: &TSEnumDeclaration<'_>) {
        if !self.collect_per_item_calls {
            return;
        }
        let scope = self.current_lexical_scope_id();
        self.bounded_domains
            .types
            .entry(scope)
            .or_default()
            .insert(declaration.id.name.to_string());
        self.bounded_domains
            .values
            .entry(scope)
            .or_default()
            .entry(declaration.id.name.to_string())
            .or_insert(BoundedValue::Enum);
    }
}

fn bounded_array_literal(expression: &Expression<'_>) -> bool {
    matches!(expression.get_inner_expression(), Expression::ArrayExpression(_))
}

fn array_type_inner<'t, 'a>(ty: &'t oxc_ast::ast::TSType<'a>) -> &'t oxc_ast::ast::TSType<'a> {
    use oxc_ast::ast::{TSType, TSTypeOperatorOperator};
    match ty {
        TSType::TSParenthesizedType(inner) => array_type_inner(&inner.type_annotation),
        TSType::TSTypeOperatorType(operator) if operator.operator == TSTypeOperatorOperator::Readonly => {
            array_type_inner(&operator.type_annotation)
        }
        _ => ty,
    }
}

impl ImportCollector {
    fn builtin_bounded_object(&self) -> bool {
        !self.bounded_domains.imported_object && self.callee_binding_scope("Object").is_none()
    }

    fn record_bounded_import(&mut self, import: &ImportDeclaration<'_>) {
        for specifier in import.specifiers.iter().flatten() {
            let (name, type_only) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(specifier) => (
                    specifier.local.name.as_str(),
                    import.import_kind.is_type() || specifier.import_kind.is_type(),
                ),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
                    (specifier.local.name.as_str(), import.import_kind.is_type())
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
                    (specifier.local.name.as_str(), import.import_kind.is_type())
                }
            };
            if !type_only && import.source.value == "sql-template-strings" {
                let tag = match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => true,
                    ImportDeclarationSpecifier::ImportSpecifier(specifier) => {
                        matches!(specifier.imported.name().as_str(), "default" | "SQL")
                    }
                    _ => false,
                };
                if tag {
                    self.bounded_domains.sql_tags.insert(name.to_string());
                }
            }
            if matches!(name, "Array" | "ReadonlyArray") {
                self.bounded_domains.imported_array_types.insert(name.to_string());
            }
            self.bounded_domains.imported_record |= name == "Record";
            self.bounded_domains.imported_object |= name == "Object" && !type_only;
            self.bounded_domains.imported_math |= name == "Math" && !type_only;
        }
    }
}
