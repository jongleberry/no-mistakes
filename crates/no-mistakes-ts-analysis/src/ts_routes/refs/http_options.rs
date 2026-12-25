fn local_url(call: &oxc_ast::ast::CallExpression, bindings: &RouterBindings<'_>) -> Option<String> {
    if bindings.fetch_shadowed
        || !matches!(&call.callee, Expression::Identifier(id) if id.name == "fetch")
    {
        return None;
    }
    local_url_arg(call.arguments.first()?, bindings)
}

fn local_url_arg(arg: &Argument, bindings: &RouterBindings<'_>) -> Option<String> {
    if bindings.url_shadowed {
        return None;
    }
    let Argument::NewExpression(url) = arg else {
        return None;
    };
    if !matches!(&url.callee, Expression::Identifier(id) if id.name == "URL") {
        return None;
    }
    let Argument::StaticMemberExpression(base) = url.arguments.get(1)? else {
        return None;
    };
    let local = match &base.object {
        Expression::Identifier(id) => id.name == "location",
        Expression::StaticMemberExpression(member) => {
            member.property.name == "location"
                && matches!(&member.object, Expression::Identifier(id) if id.name == "window")
        }
        _ => false,
    };
    if !local || base.property.name != "origin" {
        return None;
    }
    first_arg_pattern(&url.arguments).filter(|path| !path.starts_with("//"))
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
