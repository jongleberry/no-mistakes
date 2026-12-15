type BoundedGuard = Vec<(usize, String)>;
#[derive(Clone, Copy)]
enum BoundedValue {
    Unknown,
    Number(f64),
    Clamped(f64),
    Array { scalar_elements: bool },
    FreshArray,
    MutableArray(u32),
    Tuple,
    Sequence,
    Keys,
    Enum,
}
#[derive(Default)]
struct BoundedDomains {
    values: FxHashMap<usize, FxHashMap<String, BoundedValue>>,
    types: FxHashMap<usize, FxHashSet<String>>,
    array_types: FxHashMap<usize, FxHashSet<String>>,
    array_origins: FxHashMap<usize, FxHashMap<String, u32>>,
    invalidated_arrays: FxHashSet<u32>,
    sources: ChunkSources,
    imported_record: bool,
    imported_object: bool,
    imported_math: bool,
    math_written: bool,
    imported_array_types: FxHashSet<String>,
    sql_tags: FxHashSet<String>,
    sql_tag_aliases: FxHashMap<usize, FxHashSet<String>>,
    module_sql_tag_aliases: FxHashMap<String, Vec<oxc_span::Span>>,
    value_binding_spans: FxHashMap<u32, u32>,
}
impl ImportCollector {
    fn bounded_value(&self, name: &str) -> Option<BoundedValue> {
        self.bounded_value_binding(name).map(|(_, value)| value)
    }

    fn bounded_value_binding(&self, name: &str) -> Option<(usize, BoundedValue)> {
        for (depth, scope) in self.lexical_scope_ids.iter().enumerate().rev() {
            if let Some(value) = self
                .bounded_domains
                .values
                .get(scope)
                .and_then(|map| map.get(name))
            {
                return Some((*scope, *value));
            }
            if self.local_stack[depth].contains(name) {
                return None;
            }
        }
        None
    }

    fn bounded_number(&self, expression: &Expression<'_>) -> Option<f64> {
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::NumericLiteral(number)
                if number.value.is_finite()
                    && number.value.fract() == 0.0
                    && number.value.abs() <= 9_007_199_254_740_991.0 =>
            {
                Some(number.value)
            }
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_ast::ast::UnaryOperator::UnaryNegation =>
            {
                self.bounded_number(&unary.argument).map(|value| -value)
            }
            Expression::Identifier(id) => match self.bounded_value(id.name.as_str())? {
                BoundedValue::Number(value) => Some(value),
                _ => None,
            },
            _ => None,
        }
    }

    fn record_bounded_declaration(&mut self, declaration: &VariableDeclaration<'_>) {
        for declarator in &declaration.declarations {
            let binding = binding_identifier_name(&declarator.id);
            let name = binding.filter(|_| declaration.kind == VariableDeclarationKind::Const);
            self.record_chunk_settings(name, declarator.init.as_ref());
            let array_alias = name.zip(declarator.init.as_ref())
                .is_some_and(|(name, init)| self.record_bounded_array_alias(name, init));
            if let Some(init) = declarator.init.as_ref().filter(|_| !array_alias) {
                self.invalidate_bounded_expression(init);
                if declaration.kind == VariableDeclarationKind::Let && bounded_array_literal(init) {
                    self.record_fresh_array(declarator);
                }
            }
            let Some(name) = name else {
                continue;
            };
            let value = declarator
                .init
                .as_ref()
                .and_then(|init| {
                    if self.collect_per_item_calls {
                        self.record_bounded_sql_tag_alias(name, init, declarator.span.start);
                    }
                    self.bounded_numeric_initializer(init)
                        .or_else(|| {
                            if literal_const_tuple(init) {
                                Some(BoundedValue::Tuple)
                            } else if literal_fixed_tuple(init) {
                                Some(BoundedValue::Sequence)
                            } else if array_alias || bounded_array_literal(init) || self.bounded_array_copy(init) {
                                Some(if array_alias { BoundedValue::Array { scalar_elements: false } } else { BoundedValue::FreshArray })
                            } else {
                                None
                            }
                        })
                })
                .or_else(|| {
                    let ty = &declarator.type_annotation.as_ref()?.type_annotation;
                    self.record_key_bound(ty, declarator.init.as_ref())
                });
            if let Some(value) = value {
                self.bounded_domains.values.entry(self.current_lexical_scope_id())
                    .or_default().entry(name.to_string()).or_insert(value);
            }
        }
    }

    fn bounded_binding_guard(&self, name: &str, keys: bool) -> Option<BoundedGuard> {
        let (scope, value) = self.bounded_value_binding(name)?;
        let closed = match value {
            BoundedValue::Keys | BoundedValue::Enum => keys,
            BoundedValue::Tuple | BoundedValue::Sequence => !keys,
            _ => false,
        };
        closed.then(|| vec![(scope, name.to_string())])
    }

    fn closed_iteration(&self, expression: &Expression<'_>) -> Option<BoundedGuard> {
        if literal_fixed_tuple(expression) {
            return Some(Vec::new());
        }
        match expression {
            Expression::Identifier(id) => self.bounded_binding_guard(id.name.as_str(), false),
            Expression::CallExpression(call) if self.builtin_bounded_object() => {
                let callee = simple_callee_name(&call.callee)?;
                if !matches!(
                    callee.as_str(),
                    "Object.entries" | "Object.keys" | "Object.values"
                ) || call.arguments.len() != 1
                {
                    return None;
                }
                let Some(Expression::Identifier(id)) = call.arguments[0].as_expression() else {
                    return None;
                };
                self.bounded_binding_guard(id.name.as_str(), true)
            }
            _ => None,
        }
    }
}
fn literal_const_tuple(expression: &Expression<'_>) -> bool {
    let Expression::TSAsExpression(assertion) = expression else {
        return false;
    };
    let oxc_ast::ast::TSType::TSTypeReference(reference) = &assertion.type_annotation else {
        return false;
    };
    if type_reference_name(reference).as_deref() != Some("const") {
        return false;
    }
    let Expression::ArrayExpression(array) = &assertion.expression else {
        return false;
    };
    array.elements.iter().all(|element| {
        element.as_expression().is_some_and(|item| {
            matches!(
                item,
                Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
            )
        })
    })
}

fn literal_fixed_tuple(expression: &Expression<'_>) -> bool {
    let Expression::TSAsExpression(assertion) = expression else {
        return false;
    };
    let oxc_ast::ast::TSType::TSTypeReference(reference) = &assertion.type_annotation else {
        return false;
    };
    if type_reference_name(reference).as_deref() != Some("const") {
        return false;
    }
    let Expression::ArrayExpression(array) = &assertion.expression else {
        return false;
    };
    array
        .elements
        .iter()
        .all(|element| element.as_expression().is_some())
}
