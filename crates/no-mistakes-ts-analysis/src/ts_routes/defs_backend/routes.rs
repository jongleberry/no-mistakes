fn extract_route_from_chain(expr: &Expression, register_object: &str) -> Option<String> {
    if let Expression::CallExpression(call) = expr {
        if let Some(member) = call.callee.as_member_expression() {
            let prop = no_mistakes_ts_facts::ast::member_property_name(member)
                .unwrap_or(std::borrow::Cow::Borrowed(""));
            if prop == "route" {
                if let Expression::Identifier(ident) = member.object() {
                    if ident.name.as_str() == register_object {
                        return route_arg(call.arguments.first());
                    }
                }
            } else {
                return extract_route_from_chain(member.object(), register_object);
            }
        }
    }
    None
}

fn direct_route_arg(
    call: &oxc_ast::ast::CallExpression,
    callee_object: &Expression,
    register_object: &str,
) -> Option<String> {
    let Expression::Identifier(ident) = callee_object else {
        return None;
    };
    if ident.name.as_str() != register_object {
        return None;
    }
    let route = route_arg(call.arguments.first())?;
    // `app.get("env")` reads a setting. A registration has a path or a handler.
    (call.arguments.len() > 1 || route.starts_with('/')).then_some(route)
}

fn record_registration(
    call: &oxc_ast::ast::CallExpression,
    register_object: &str,
    global_this_visible: bool,
    allow_serve: bool,
    source: &str,
    const_strings: &HashMap<String, String>,
    results: &mut Vec<(String, u32)>,
) {
    let Some(member) = call.callee.as_member_expression() else {
        return;
    };
    let prop = no_mistakes_ts_facts::ast::member_property_name(member);
    if prop
        .as_deref()
        .is_some_and(|verb| HTTP_VERBS.contains(&verb))
    {
        if let Some(pattern) = direct_route_arg(call, member.object(), register_object)
            .or_else(|| extract_route_from_chain(member.object(), register_object))
        {
            results.push((
                pattern,
                byte_offset_to_line(source, call.span.start as usize),
            ));
        }
    } else if allow_serve && prop.as_deref() == Some("serve") {
        collect_bun_serve_routes(
            call,
            member.object(),
            register_object,
            global_this_visible,
            source,
            const_strings,
            results,
        );
    }
}

fn route_arg(arg: Option<&Argument>) -> Option<String> {
    match arg? {
        Argument::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Argument::TemplateLiteral(tpl) if tpl.expressions.is_empty() => {
            Some(static_template_literal(tpl))
        }
        _ => None,
    }
}

fn static_template_literal(tpl: &TemplateLiteral) -> String {
    tpl.quasis
        .iter()
        .filter_map(|quasi| {
            quasi
                .value
                .cooked
                .map(|_| no_mistakes_ts_facts::ast::template_quasi_text(quasi))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn collect_bun_serve_routes(
    call: &oxc_ast::ast::CallExpression,
    callee_object: &Expression,
    register_object: &str,
    global_this_visible: bool,
    source: &str,
    const_strings: &HashMap<String, String>,
    results: &mut Vec<(String, u32)>,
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
        if matches!(unwrap_ts_wrappers(&entry.value), Expression::BooleanLiteral(b) if !b.value) {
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
            results.push((
                route,
                byte_offset_to_line(source, entry.span.start as usize),
            ));
        }
    }
}

fn record_var_decl_const_strings(
    var_decl: &oxc_ast::ast::VariableDeclaration,
    const_strings: &mut Rc<HashMap<String, String>>,
) {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    for decl in &var_decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            clear_binding_pattern_names(&decl.id, const_strings);
            continue;
        };
        let value = (var_decl.kind == VariableDeclarationKind::Const)
            .then_some(decl.init.as_ref())
            .flatten()
            .and_then(|init| match unwrap_ts_wrappers(init) {
                Expression::StringLiteral(s) => {
                    Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned())
                }
                Expression::TemplateLiteral(tpl) if tpl.expressions.is_empty() => {
                    Some(static_template_literal(tpl))
                }
                _ => None,
            });
        set_const_string(const_strings, id.name.as_str(), value);
    }
}
