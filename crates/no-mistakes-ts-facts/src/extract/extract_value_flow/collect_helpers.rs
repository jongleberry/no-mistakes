use super::{
    fx_map, type_reference_name, BindingPattern, Expression, ImportCollector, ValueType,
    VariableDeclaration, VariableDeclarationKind,
};

pub(super) fn direct_arrow(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::ArrowFunctionExpression(_) => true,
        Expression::ParenthesizedExpression(parenthesized) => {
            direct_arrow(&parenthesized.expression)
        }
        _ => false,
    }
}

impl ImportCollector {
    pub(in super::super) fn record_value_declaration(
        &mut self,
        declaration: &VariableDeclaration<'_>,
    ) {
        let immutable = matches!(
            declaration.kind,
            VariableDeclarationKind::Const
                | VariableDeclarationKind::Using
                | VariableDeclarationKind::AwaitUsing
        );
        for declarator in &declaration.declarations {
            self.record_value_binding(declarator, immutable);
            self.note_identifier_local(declaration.kind, declarator);
            // `const { sort } = options` reads a member, as `options.sort` does.
            if let (BindingPattern::ObjectPattern(_), Some(init)) =
                (&declarator.id, &declarator.init)
            {
                self.mark_member_object_registry(init);
            }
        }
    }
    pub(super) fn parameter_type_reference(
        &self,
        param: &oxc_ast::ast::FormalParameter<'_>,
    ) -> Option<ValueType> {
        Some(self.annotation_shape(&param.type_annotation.as_ref()?.type_annotation))
    }

    pub(in super::super) fn annotation_shape(
        &self,
        annotation: &oxc_ast::ast::TSType<'_>,
    ) -> ValueType {
        use oxc_ast::ast::TSType;
        match annotation {
            _ if finite_string_type(annotation) => ValueType::FiniteStringLiterals,
            TSType::TSParenthesizedType(inner) => self.annotation_shape(&inner.type_annotation),
            TSType::TSTypeReference(reference) => {
                let Some(name) = type_reference_name(reference) else {
                    return ValueType::Unknown;
                };
                let root = name.split('.').next().unwrap_or(&name);
                if self.type_parameter_shadows(root)
                    || self
                        .type_local_stack
                        .iter()
                        .skip(1)
                        .any(|scope| scope.contains(root))
                {
                    return ValueType::Unknown;
                }
                if name == "NonNullable"
                    && !self.hoisted_non_nullable_type_import
                    && !self.type_binding_shadows(root)
                    && !self.imported_bindings.contains(root)
                    && !self.predeclared_imported_bindings.contains(root)
                {
                    return reference
                        .type_arguments
                        .as_ref()
                        .filter(|arguments| arguments.params.len() == 1)
                        .map_or(ValueType::Unknown, |arguments| {
                            self.annotation_shape(&arguments.params[0])
                        });
                }
                ValueType::Reference(name)
            }
            TSType::TSIndexedAccessType(indexed) => {
                if let Some(name) = element_of_typeof(indexed) {
                    return if self
                        .callee_binding_scope(&name)
                        .is_none_or(|scope| scope == 0)
                    {
                        ValueType::Element(name)
                    } else {
                        ValueType::Unknown
                    };
                }
                if let TSType::TSLiteralType(literal) = &indexed.index_type {
                    if let oxc_ast::ast::TSLiteral::StringLiteral(key) = &literal.literal {
                        return ValueType::Member(
                            Box::new(self.annotation_shape(&indexed.object_type)),
                            crate::ast::js_literal(key).into_owned(),
                        );
                    }
                }
                ValueType::Unknown
            }
            TSType::TSTypeLiteral(literal) => {
                let mut properties = fx_map();
                for member in &literal.members {
                    if let oxc_ast::ast::TSSignature::TSPropertySignature(property) = member {
                        if !property.key.is_computed() {
                            if let (Some(key), Some(annotation)) = (
                                crate::syntax_helpers::static_property_key_name(&property.key),
                                &property.type_annotation,
                            ) {
                                properties.insert(
                                    key.to_string(),
                                    self.annotation_shape(&annotation.type_annotation),
                                );
                            }
                        }
                    }
                }
                ValueType::Object(properties)
            }
            TSType::TSFunctionType(function) if function.type_parameters.is_none() => {
                ValueType::Signature(
                    function
                        .params
                        .items
                        .iter()
                        .map(|param| {
                            self.parameter_type_reference(param)
                                .unwrap_or(ValueType::Unknown)
                        })
                        .collect(),
                )
            }
            TSType::TSNumberKeyword(_) | TSType::TSBigIntKeyword(_) => ValueType::Number,
            TSType::TSUnionType(union) => self.nullable_shape(union),
            _ => ValueType::Unknown,
        }
    }

    /// `T | null`, `T | undefined` or both. Any other union has no known shape.
    fn nullable_shape(&self, union: &oxc_ast::ast::TSUnionType<'_>) -> ValueType {
        use oxc_ast::ast::TSType;
        let mut arms = union.types.iter().filter(|arm| {
            !matches!(
                arm,
                TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)
            )
        });
        let shape = match arms.clone().count() {
            count if count == 0 || count == union.types.len() => ValueType::Unknown,
            1 => arms
                .next()
                .map_or(ValueType::Unknown, |arm| self.annotation_shape(arm)),
            _ if arms.all(finite_string_type) => ValueType::FiniteStringLiterals,
            _ => ValueType::Unknown,
        };
        if shape == ValueType::Unknown {
            return shape;
        }
        ValueType::Nullable(Box::new(shape))
    }
}

fn finite_string_type(annotation: &oxc_ast::ast::TSType<'_>) -> bool {
    use oxc_ast::ast::TSType;
    match annotation {
        TSType::TSLiteralType(literal) => {
            matches!(literal.literal, oxc_ast::ast::TSLiteral::StringLiteral(_))
        }
        TSType::TSUnionType(union) => {
            !union.types.is_empty() && union.types.iter().all(finite_string_type)
        }
        TSType::TSParenthesizedType(inner) => finite_string_type(&inner.type_annotation),
        _ => false,
    }
}

fn element_of_typeof(indexed: &oxc_ast::ast::TSIndexedAccessType<'_>) -> Option<String> {
    use oxc_ast::ast::{TSType, TSTypeQueryExprName};
    if !matches!(indexed.index_type, TSType::TSNumberKeyword(_)) {
        return None;
    }
    let mut object = &indexed.object_type;
    while let TSType::TSParenthesizedType(inner) = object {
        object = &inner.type_annotation;
    }
    let TSType::TSTypeQuery(query) = object else {
        return None;
    };
    match &query.expr_name {
        TSTypeQueryExprName::IdentifierReference(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}
