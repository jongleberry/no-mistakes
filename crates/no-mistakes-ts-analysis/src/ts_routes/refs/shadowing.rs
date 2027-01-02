fn router_method_binding_name<'a>(pattern: &BindingPattern<'a>) -> Option<&'a str> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        BindingPattern::AssignmentPattern(assign) => router_method_binding_name(&assign.left),
        _ => None,
    }
}

fn remove_shadowed_name(name: &str, bindings: &mut RouterBindings<'_>) {
    remove_shared(&mut bindings.axios, name);
    remove_shared_map(&mut bindings.playwright_tests, name);
    remove_shared_map(&mut bindings.playwright_request, name);
    remove_shared(&mut bindings.playwright_request_factory, name);
    remove_shared_map(&mut bindings.playwright_namespaces, name);
    remove_shared_map(&mut bindings.playwright_pages, name);
    remove_shared_map(&mut bindings.playwright_local_fixtures, name);
    remove_shared_map(&mut bindings.playwright_candidate_fixtures, name);
    remove_shared(&mut bindings.playwright_base_urls, name);
    remove_shared(&mut bindings.playwright_merge_tests, name);
    bindings.url_shadowed |= matches!(name, "URL" | "location" | "window");
    remove_shared(&mut bindings.objects, name);
    remove_shared(&mut bindings.methods, name);
    remove_shared(&mut bindings.redirects, name);
    if name == "fetch" {
        bindings.fetch_shadowed = true;
    }
}

fn remove_shadowed_function_binding(
    func: &oxc_ast::ast::Function,
    bindings: &mut RouterBindings<'_>,
) {
    if let Some(id) = &func.id {
        remove_shadowed_name(id.name.as_str(), bindings);
    }
}

fn remove_shadowed_class_binding(class: &oxc_ast::ast::Class, bindings: &mut RouterBindings<'_>) {
    if let Some(id) = &class.id {
        remove_shadowed_name(id.name.as_str(), bindings);
    }
}

fn remove_shadowed_binding(pattern: &BindingPattern, bindings: &mut RouterBindings<'_>) {
    no_mistakes_ts_facts::ast::for_each_binding_name(pattern, &mut |name| {
        remove_shadowed_name(name, bindings);
    });
}

fn is_real_fetch_package(source: &str) -> bool {
    matches!(
        source,
        "cross-fetch"
            | "isomorphic-fetch"
            | "isomorphic-unfetch"
            | "whatwg-fetch"
            | "node-fetch"
            | "undici"
            | "unfetch"
    )
}

fn is_global_object_name(expr: &Expression<'_>) -> bool {
    matches!(
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr),
        Expression::Identifier(id) if matches!(id.name.as_str(), "window" | "globalThis" | "self")
    )
}

fn object_pattern_binds_fetch(pattern: &BindingPattern<'_>) -> bool {
    let inner = match pattern {
        BindingPattern::AssignmentPattern(assign) => &assign.left,
        other => other,
    };
    let BindingPattern::ObjectPattern(obj) = inner else {
        return false;
    };
    obj.properties.iter().any(|prop| {
        no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref() == Some("fetch")
            && router_method_binding_name(&prop.value) == Some("fetch")
    })
}

fn is_global_fetch_alias(id: &BindingPattern<'_>, init: Option<&Expression<'_>>) -> bool {
    let Some(init) = init.map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers) else {
        return false;
    };
    if object_pattern_binds_fetch(id) {
        return is_global_object_name(init);
    }
    if !matches!(id, BindingPattern::BindingIdentifier(ident) if ident.name.as_str() == "fetch") {
        return false;
    }
    let candidate = match init {
        Expression::CallExpression(call) => {
            let Some(member) = call.callee.as_member_expression() else {
                return false;
            };
            if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("bind") {
                return false;
            }
            no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object())
        }
        other => other,
    };
    candidate.as_member_expression().is_some_and(|member| {
        no_mistakes_ts_facts::ast::member_property_name(member).as_deref() == Some("fetch")
            && is_global_object_name(member.object())
    })
}

fn remove_shadowed_var_decl(
    decl: &oxc_ast::ast::VariableDeclarator<'_>,
    bindings: &mut RouterBindings<'_>,
) {
    remove_shadowed_binding(&decl.id, bindings);
    if is_global_fetch_alias(&decl.id, decl.init.as_ref()) {
        bindings.fetch_shadowed = false;
    }
}

fn remove_shadowed_parameters<'a>(
    params: &oxc_ast::ast::FormalParameters<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    for param in &params.items {
        let keeps_real_fetch = object_pattern_binds_fetch(&param.pattern);
        remove_shadowed_binding(&param.pattern, bindings);
        if keeps_real_fetch {
            bindings.fetch_shadowed = false;
        }
    }
    if let Some(rest) = &params.rest {
        remove_shadowed_binding(&rest.rest.argument, bindings);
    }
}
