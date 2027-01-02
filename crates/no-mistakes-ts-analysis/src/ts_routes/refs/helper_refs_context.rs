#[expect(clippy::too_many_arguments, reason = "Borrowed visitor context")]
fn collect_route_context_helper_ref<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    source: &str,
    file: &str,
    router_bindings: &RouterBindings<'a>,
    fetch_env: &crate::fetch_method::FetchMethodEnv<'_, 'a>,
    helper_bindings: &RouteHelperBindings,
    local_helpers: &HashSet<String>,
    refs: &mut Vec<RouteHelperRef>,
) {
    let Some(is_fetch) = callee_route_context_kind(&call.callee, router_bindings) else {
        return;
    };

    let Some(first) = call.arguments.first() else {
        return;
    };
    let Some(expr) = first.as_expression() else {
        return;
    };
    let (method, kind) = if is_fetch {
        (
            crate::fetch_method::extract_fetch_method(&call.arguments, fetch_env),
            RouteRefKind::Request,
        )
    } else {
        (Some("GET".to_string()), RouteRefKind::Navigation)
    };
    push_helper_refs_from_expression(
        expr,
        source,
        file,
        call.span.start as usize,
        method,
        kind,
        helper_bindings,
        local_helpers,
        refs,
    );
}

fn callee_route_context_kind(expr: &Expression, router_bindings: &RouterBindings<'_>) -> Option<bool> {
    match expr {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if name == "fetch" && !router_bindings.fetch_shadowed {
                Some(true)
            } else if router_bindings.redirects.contains(name)
                || router_bindings.methods.contains(name)
            {
                Some(false)
            } else {
                None
            }
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => {
                callee_route_context_kind(&call.callee, router_bindings)
            }
            other => other
                .as_member_expression()
                .and_then(|member| member_route_context_kind(member, router_bindings)),
        },
        other => other
            .as_member_expression()
            .and_then(|member| member_route_context_kind(member, router_bindings)),
    }
}

fn member_route_context_kind(
    member: &oxc_ast::ast::MemberExpression<'_>,
    router_bindings: &RouterBindings<'_>,
) -> Option<bool> {
    let property = no_mistakes_ts_facts::ast::member_property_name(member)?;
    if property == "fetch" {
        return matches!(
            member.object(),
            Expression::Identifier(ident)
                if matches!(ident.name.as_str(), "globalThis" | "window" | "self")
        )
        .then_some(true);
    }
    if property != "push" && property != "replace" && property != "prefetch" {
        return None;
    }
    matches!(
        member.object(),
        Expression::Identifier(ident) if router_bindings.objects.contains(ident.name.as_str())
    )
    .then_some(false)
}

#[expect(clippy::too_many_arguments, reason = "Borrowed visitor context")]
fn push_helper_refs_from_expression(
    expr: &Expression,
    source: &str,
    file: &str,
    offset: usize,
    method: Option<String>,
    kind: RouteRefKind,
    helper_bindings: &RouteHelperBindings,
    local_helpers: &HashSet<String>,
    refs: &mut Vec<RouteHelperRef>,
) {
    let mut candidates = Vec::new();
    collect_route_helper_callee_names(expr, helper_bindings, local_helpers, &mut candidates);
    let line = byte_offset_to_line(source, offset);
    // `candidate.callee` is the file-level name that the call was resolved to. A
    // local declaration can reuse that name, so it is not looked up again here.
    refs.extend(candidates.into_iter().map(|candidate| RouteHelperRef {
        file: file.to_string(),
        line,
        callee: candidate.callee,
        wrapper_pattern: (candidate.wrapper_pattern != ROUTE_HELPER_REF_PATTERN_MARKER)
            .then_some(candidate.wrapper_pattern),
        method: method.clone(),
        kind,
    }));
}

fn property_key_is_pathname(key: &PropertyKey<'_>) -> bool {
    match key {
        PropertyKey::StaticIdentifier(id) => id.name == "pathname",
        PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => {
            s.value == "pathname"
        }
        _ => false,
    }
}

fn route_helper_callee_name_from_callee(callee: &Expression) -> Option<String> {
    match callee {
        Expression::Identifier(id) => Some(id.name.as_str().to_string()),
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => {
                route_helper_callee_name_from_callee(&call.callee)
            }
            other => route_helper_callee_name_from_member(other.as_member_expression()?),
        },
        other => route_helper_callee_name_from_member(other.as_member_expression()?),
    }
}

fn route_helper_callee_name_from_member(
    member: &oxc_ast::ast::MemberExpression<'_>,
) -> Option<String> {
    let object = match member.object() {
        Expression::Identifier(id) => id.name.as_str(),
        _ => return None,
    };
    let property = no_mistakes_ts_facts::ast::member_property_name(member)?;
    Some(format!("{object}.{property}"))
}

fn property_key_is_route_href(key: &PropertyKey<'_>) -> bool {
    match key {
        PropertyKey::StaticIdentifier(id) => matches!(id.name.as_str(), "href" | "to" | "pathname"),
        PropertyKey::StaticStringLiteral(s) | PropertyKey::StringLiteral(s) => matches!(
            no_mistakes_ts_facts::ast::js_literal(s).as_ref(),
            "href" | "to" | "pathname"
        ),
        _ => false,
    }
}
