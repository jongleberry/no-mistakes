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
    results: &mut Vec<BackendRoute>,
) {
    let Some(member) = call.callee.as_member_expression() else {
        return;
    };
    let prop = no_mistakes_ts_facts::ast::member_property_name(member);
    if let Some(verb) = prop.as_deref().filter(|verb| HTTP_VERBS.contains(verb)) {
        if let Some(pattern) = direct_route_arg(call, member.object(), register_object)
            .or_else(|| extract_route_from_chain(member.object(), register_object))
        {
            let method = verb.to_ascii_uppercase();
            let implicit_head = method == "GET";
            results.push(BackendRoute {
                route: pattern,
                method,
                line: byte_offset_to_line(source, call.span.start as usize),
                implicit_head,
            });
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

include!("routes_bun.rs");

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
