fn collect_bun_serve_routes(
    call: &oxc_ast::ast::CallExpression,
    callee_object: &Expression,
    register_object: &str,
    global_this_visible: bool,
    source: &str,
    const_strings: &HashMap<String, String>,
    results: &mut Vec<BackendRoute>,
) {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::{ObjectPropertyKind, PropertyKey};

    let object = unwrap_ts_wrappers(callee_object);
    let matches_register = match object {
        Expression::Identifier(id) => id.name.as_str() == register_object,
        _ if register_object == "Bun" && global_this_visible => {
            object.as_member_expression().is_some_and(|inner| {
                no_mistakes_ts_facts::ast::member_property_name(inner).as_deref() == Some("Bun")
                    && matches!(
                        unwrap_ts_wrappers(inner.object()),
                        Expression::Identifier(id) if id.name == "globalThis"
                    )
            })
        }
        _ => false,
    };
    if !matches_register {
        return;
    }
    let Some(Expression::ObjectExpression(options)) = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(unwrap_ts_wrappers)
    else {
        return;
    };
    let Some(Expression::ObjectExpression(routes_obj)) =
        options.properties.iter().find_map(|p| match p {
            ObjectPropertyKind::ObjectProperty(prop)
                if no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                    == Some("routes") =>
            {
                Some(unwrap_ts_wrappers(&prop.value))
            }
            _ => None,
        })
    else {
        return;
    };
    for prop in &routes_obj.properties {
        let ObjectPropertyKind::ObjectProperty(entry) = prop else {
            continue;
        };
        let value = unwrap_ts_wrappers(&entry.value);
        if matches!(value, Expression::BooleanLiteral(b) if !b.value) {
            continue;
        }
        let route = match &entry.key {
            PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
                Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned())
            }
            PropertyKey::TemplateLiteral(tpl) if tpl.expressions.is_empty() => {
                Some(static_template_literal(tpl))
            }
            PropertyKey::Identifier(id) => const_strings.get(id.name.as_str()).cloned(),
            _ => None,
        };
        if let Some(route) = route.filter(|r| r.starts_with('/')) {
            let line = byte_offset_to_line(source, entry.span.start as usize);
            push_bun_entry_routes(route, value, line, results);
        }
    }
}

fn push_bun_entry_routes(
    route: String,
    value: &Expression<'_>,
    line: u32,
    results: &mut Vec<BackendRoute>,
) {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::ObjectPropertyKind;

    let Expression::ObjectExpression(methods_obj) = value else {
        results.push(BackendRoute {
            route,
            method: "ALL".to_string(),
            line,
            implicit_head: false,
        });
        return;
    };
    let mut has_unknown = false;
    for prop in &methods_obj.properties {
        let ObjectPropertyKind::ObjectProperty(entry) = prop else {
            has_unknown = true;
            continue;
        };
        if matches!(unwrap_ts_wrappers(&entry.value), Expression::BooleanLiteral(b) if !b.value) {
            continue;
        }
        let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&entry.key) else {
            has_unknown = true;
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if HTTP_VERBS.contains(&lower.as_str()) {
            let method = lower.to_ascii_uppercase();
            let implicit_head = method == "GET";
            results.push(BackendRoute {
                route: route.clone(),
                method,
                line,
                implicit_head,
            });
        } else {
            has_unknown = true;
        }
    }
    if has_unknown {
        results.push(BackendRoute {
            route,
            method: "*".to_string(),
            line,
            implicit_head: false,
        });
    }
}
