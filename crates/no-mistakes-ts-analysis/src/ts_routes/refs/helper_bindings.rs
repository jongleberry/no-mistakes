#[derive(Clone, Default)]
struct RouteHelperBindings {
    identifiers: Rc<HashSet<String>>,
    namespaces: Rc<HashSet<String>>,
    aliases: Rc<HashMap<String, String>>,
}

fn collect_route_helper_bindings(
    helpers: &[RouteHelper],
    imports: &[RouteHelperImport],
) -> RouteHelperBindings {
    let mut bindings = RouteHelperBindings::default();
    for helper in helpers {
        insert_shared(&mut bindings.identifiers, helper.name.clone());
    }
    for import in imports {
        if import.imported == "*" {
            insert_shared(&mut bindings.namespaces, import.local.clone());
        } else {
            insert_shared(&mut bindings.identifiers, import.local.clone());
        }
    }
    bindings
}

fn bound_helper_callee_name(callee: &str, bindings: &RouteHelperBindings) -> Option<String> {
    if callee
        .split_once('.')
        .is_some_and(|(namespace, _)| bindings.namespaces.contains(namespace))
    {
        return Some(callee.to_string());
    }
    if !bindings.identifiers.contains(callee) {
        return None;
    }
    Some(
        bindings
            .aliases
            .get(callee)
            .cloned()
            .unwrap_or_else(|| callee.to_string()),
    )
}

fn remove_shadowed_helper_name(name: &str, bindings: &mut RouteHelperBindings) {
    remove_shared(&mut bindings.identifiers, name);
    remove_shared(&mut bindings.namespaces, name);
    remove_shared_alias(&mut bindings.aliases, name);
}

fn remove_shadowed_helper_binding(pattern: &BindingPattern, bindings: &mut RouteHelperBindings) {
    no_mistakes_ts_facts::ast::for_each_binding_name(pattern, &mut |name| {
        remove_shadowed_helper_name(name, bindings);
    });
}

fn remove_shadowed_helper_parameters(
    params: &oxc_ast::ast::FormalParameters,
    bindings: &mut RouteHelperBindings,
) {
    for param in &params.items {
        remove_shadowed_helper_binding(&param.pattern, bindings);
    }
    if let Some(rest) = &params.rest {
        remove_shadowed_helper_binding(&rest.rest.argument, bindings);
    }
}

fn remove_shadowed_helper_function_binding(
    func: &oxc_ast::ast::Function,
    bindings: &mut RouteHelperBindings,
) {
    if let Some(id) = &func.id {
        remove_shadowed_helper_name(id.name.as_str(), bindings);
    }
}

fn remove_shadowed_helper_class_binding(
    class: &oxc_ast::ast::Class,
    bindings: &mut RouteHelperBindings,
) {
    if let Some(id) = &class.id {
        remove_shadowed_helper_name(id.name.as_str(), bindings);
    }
}

fn remove_shadowed_helper_var_bindings(
    var_decl: &oxc_ast::ast::VariableDeclaration<'_>,
    bindings: &mut RouteHelperBindings,
    local_helpers: &HashSet<String>,
) {
    for decl in &var_decl.declarations {
        if !binding_identifier_name(&decl.id).is_some_and(|name| local_helpers.contains(name)) {
            remove_shadowed_helper_binding(&decl.id, bindings);
        }
        let (Some(name), Some(init)) = (binding_identifier_name(&decl.id), &decl.init) else {
            if let Some(init) = &decl.init {
                register_namespace_destructured_helper_aliases(&decl.id, init, bindings);
            }
            continue;
        };
        if let Some(target) = helper_alias_target(init, bindings) {
            insert_shared(&mut bindings.identifiers, name.to_string());
            insert_shared_alias(&mut bindings.aliases, name.to_string(), target);
        }
    }
}

fn helper_alias_target(expr: &Expression, bindings: &RouteHelperBindings) -> Option<String> {
    match expr {
        Expression::ParenthesizedExpression(paren) => {
            helper_alias_target(&paren.expression, bindings)
        }
        Expression::TSAsExpression(type_expr) => {
            helper_alias_target(&type_expr.expression, bindings)
        }
        Expression::TSSatisfiesExpression(type_expr) => {
            helper_alias_target(&type_expr.expression, bindings)
        }
        Expression::TSNonNullExpression(type_expr) => {
            helper_alias_target(&type_expr.expression, bindings)
        }
        Expression::TSTypeAssertion(type_expr) => {
            helper_alias_target(&type_expr.expression, bindings)
        }
        other => route_helper_callee_name_from_callee(other)
            .and_then(|callee| bound_helper_callee_name(&callee, bindings)),
    }
}
