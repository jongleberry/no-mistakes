fn local_url(call: &oxc_ast::ast::CallExpression, bindings: &RouterBindings<'_>) -> Option<String> {
    if bindings.fetch_shadowed
        || !matches!(&call.callee, Expression::Identifier(id) if id.name == "fetch")
    {
        return None;
    }
    local_url_arg(call.arguments.first()?, bindings)
}

fn local_url_arg(arg: &Argument, bindings: &RouterBindings<'_>) -> Option<String> {
    let Expression::NewExpression(url) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(arg.as_expression()?)
    else {
        return None;
    };
    crate::fetch_method::extract_local_origin_url(url, |_| bindings.url_shadowed)
}

fn fetch_request_pattern<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    source: &'a str,
    bindings: &RouterBindings<'_>,
    env: &crate::fetch_method::FetchMethodEnv<'_, 'a>,
) -> Option<String> {
    use crate::fetch_method::{resolve_fetch_input, ConstRequestUrl, ResolvedFetchInput};

    if bindings.fetch_shadowed {
        return None;
    }
    let first = call.arguments.first()?;
    match resolve_fetch_input(&call.arguments, source, env)? {
        ResolvedFetchInput::Argument(arg) if !std::ptr::eq(arg, first) => {
            arg_pattern(arg).or_else(|| local_url_arg(arg, bindings))
        }
        ResolvedFetchInput::ConstRequest { url, .. } => match url? {
            ConstRequestUrl::Literal(path) => Some(path),
            ConstRequestUrl::Template { normalized, .. } => Some(normalized),
            ConstRequestUrl::LocalOriginUrl(path) if !bindings.url_shadowed => Some(path),
            _ => None,
        },
        _ => None,
    }
}

fn axios_options(
    call: &oxc_ast::ast::CallExpression,
    bindings: &RouterBindings<'_>,
) -> Option<(String, String)> {
    let receiver = match &call.callee {
        Expression::StaticMemberExpression(member) if member.property.name == "request" => {
            &member.object
        }
        expr => expr,
    };
    let Expression::Identifier(id) = receiver else {
        return None;
    };
    if !bindings.axios.contains(id.name.as_str()) {
        return None;
    }
    let Argument::ObjectExpression(options) = call.arguments.first()? else {
        return None;
    };
    let mut url = None;
    let mut method = "GET".to_owned();
    for prop in &options.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.as_ref() {
            "url" => url = Some(extract_pattern_from_expression(&prop.value)?),
            "baseURL" => return None,
            "method" => {
                let Expression::StringLiteral(value) = &prop.value else {
                    return None;
                };
                method = no_mistakes_ts_facts::ast::js_literal(value).to_ascii_uppercase();
            }
            _ => {}
        }
    }
    let path = url?;
    (path.starts_with('/') && !path.starts_with("//") && !should_skip(&path))
        .then_some((path, method))
}

fn playwright_request_call(
    call: &oxc_ast::ast::CallExpression,
    bindings: &RouterBindings<'_>,
) -> Option<(String, String)> {
    let member = call.callee.as_member_expression()?;
    let verb = no_mistakes_ts_facts::ast::member_property_name(member)?;
    if !matches!(
        verb.as_ref(),
        "get" | "post" | "put" | "patch" | "delete" | "head"
    ) {
        return None;
    }
    let receiver = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object());
    let is_request = match receiver {
        Expression::Identifier(id) => bindings.playwright_request.contains(id.name.as_str()),
        other => other.as_member_expression().is_some_and(|m| {
            no_mistakes_ts_facts::ast::member_property_name(m).as_deref() == Some("request")
                && matches!(
                    no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(m.object()),
                    Expression::Identifier(id)
                        if bindings.playwright_pages.contains(id.name.as_str())
                )
        }),
    };
    if !is_request {
        return None;
    }
    let pattern = first_arg_pattern(&call.arguments)?;
    (pattern.starts_with('/') && !pattern.starts_with("//") && !should_skip(&pattern))
        .then_some((pattern, verb.to_ascii_uppercase()))
}
