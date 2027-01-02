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

fn remove_shadowed_parameters<'a>(
    params: &oxc_ast::ast::FormalParameters<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    for param in &params.items {
        remove_shadowed_binding(&param.pattern, bindings);
    }
    if let Some(rest) = &params.rest {
        remove_shadowed_binding(&rest.rest.argument, bindings);
    }
}
