impl ImportCollector {
    fn record_array_binding(
        &mut self,
        pattern: &BindingPattern<'_>,
        annotation: Option<&oxc_ast::ast::TSTypeAnnotation<'_>>,
        literal: bool,
    ) {
        if !self.collects_table_calls()
            || !(literal
                || annotation.is_some_and(|found| self.bounded_array_type(&found.type_annotation)))
        {
            return;
        }
        let Some(name) = binding_identifier_name(pattern) else {
            return;
        };
        if let Some(scope) = self.callee_binding_scope(name) {
            self.table_calls
                .arrays
                .entry(scope)
                .or_default()
                .insert(name.to_string());
        }
    }

    /// `const { [kind]: pick = fallback } = loaders`.
    fn record_table_destructured(
        &mut self,
        object: &oxc_ast::ast::ObjectPattern<'_>,
        init: &Expression<'_>,
    ) {
        if self.names_builtin_object(init) {
            return;
        }
        for property in &object.properties {
            let Some(key_expr) = property.key.as_expression() else {
                continue;
            };
            let keys = self.literal_keys(key_expr);
            if keys.as_ref().is_some_and(|keys| keys.len() <= 1) {
                continue;
            }
            let (name, default) = match &property.value {
                BindingPattern::BindingIdentifier(id) => (id.name.as_str(), None),
                BindingPattern::AssignmentPattern(pat) => match &pat.left {
                    BindingPattern::BindingIdentifier(id) => (id.name.as_str(), Some(&pat.right)),
                    _ => continue,
                },
                _ => continue,
            };
            let Some(scope) = self.callee_binding_scope(name) else {
                continue;
            };
            let mut callee = self.member_value(init, keys);
            if let Some(default) = default {
                let mut picked = true;
                let fallback = self.callee_arm(default, &mut picked);
                callee = ValueExpression::Either(
                    std::sync::Arc::new(callee),
                    std::sync::Arc::new(fallback),
                );
            }
            self.table_calls
                .aliases
                .entry(scope)
                .or_default()
                .insert(name.to_string(), callee);
        }
    }

    /// An object literal, alone or as the argument of `Object.freeze` or
    /// `Object.seal`, which return it.
    fn table_object<'b, 'a>(
        &self,
        init: &'b Expression<'a>,
    ) -> Option<(&'b Expression<'a>, &'b ObjectExpression<'a>)> {
        let expression = match crate::syntax_helpers::unwrap_ts_wrappers(init) {
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = &call.callee else {
                    return None;
                };
                let frozen = matches!(member.property.name.as_str(), "freeze" | "seal")
                    && self.unbound_name(&member.object) == Some("Object");
                let argument = call.arguments.first().filter(|_| frozen)?;
                crate::syntax_helpers::unwrap_ts_wrappers(argument.as_expression()?)
            }
            other => other,
        };
        match expression {
            Expression::ObjectExpression(object) => Some((expression, object)),
            _ => None,
        }
    }
}

/// Write the literal and `new` members of `object` into `value`, nested tables
/// included. False when there is none.
fn mark_literals(object: &ObjectExpression<'_>, value: &mut ValueExpression) -> bool {
    let mut marked = false;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let Some(key) = extract_value_flow::write_targets::property_key(&property.key) else {
            continue;
        };
        let member = crate::syntax_helpers::unwrap_ts_wrappers(&property.value);
        match value {
            ValueExpression::Object(fields, _) => marked |= mark_field(fields, &key, member),
            ValueExpression::OpenObject(fields, spreads, _) => {
                marked |= mark_field(fields, &key, member);
                // Members before a spread are kept as an object of their own.
                for spread in std::sync::Arc::make_mut(spreads) {
                    if let ValueExpression::Object(fields, _) = spread {
                        marked |= mark_field(fields, &key, member);
                    }
                }
            }
            _ => {}
        }
    }
    marked
}

fn mark_field(
    fields: &mut std::sync::Arc<FxHashMap<String, ValueExpression>>,
    key: &str,
    member: &Expression<'_>,
) -> bool {
    // A later member of the same name replaced the literal.
    let Some(value) = fields.get(key) else {
        return false;
    };
    let literal = match member {
        // `new X()` is recorded among the calls of the file.
        Expression::NewExpression(new) => ValueExpression::Call(new.span.start, new.span.end),
        Expression::ObjectExpression(nested) => {
            let mut value = value.clone();
            if !mark_literals(nested, &mut value) {
                return false;
            }
            value
        }
        _ if (member.is_literal() || matches!(member, Expression::TemplateLiteral(_)))
            && *value == ValueExpression::Unknown =>
        {
            ValueExpression::Scalar(true)
        }
        _ => return false,
    };
    std::sync::Arc::make_mut(fields).insert(key.to_string(), literal);
    true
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

/// The callee as the code writes it (unsupported sub-expressions print as
/// `<expression>`), for reports and `allow` entries.
fn table_label(expr: &Expression<'_>) -> String {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => id.name.to_string(),
        Expression::ThisExpression(_) => "this".to_string(),
        Expression::StringLiteral(text) => format!("\"{}\"", crate::ast::js_literal(text)),
        Expression::NumericLiteral(number) => number.value.to_string(),
        Expression::StaticMemberExpression(member) => {
            format!("{}.{}", table_label(&member.object), member.property.name)
        }
        Expression::ComputedMemberExpression(member) => {
            format!(
                "{}[{}]",
                table_label(&member.object),
                table_label(&member.expression)
            )
        }
        Expression::LogicalExpression(logical) => format!(
            "{} {} {}",
            table_label(&logical.left),
            logical.operator.as_str(),
            table_label(&logical.right)
        ),
        Expression::ConditionalExpression(value) => format!(
            "{} ? {} : {}",
            table_label(&value.test),
            table_label(&value.consequent),
            table_label(&value.alternate)
        ),
        _ => "<expression>".to_string(),
    }
}
