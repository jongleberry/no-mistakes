enum PlaywrightCallKind {
    Verb(String),
    Fetch,
    ComputedMethod,
}

fn playwright_request_receiver_origin(
    member: &oxc_ast::ast::MemberExpression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<PlaywrightTestOrigin> {
    let receiver = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object());
    match receiver {
        Expression::Identifier(id) => bindings.playwright_request.get(id.name.as_str()).cloned(),
        other => other.as_member_expression().and_then(|req| {
            (no_mistakes_ts_facts::ast::member_property_name(req).as_deref() == Some("request"))
                .then(|| match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(req.object()) {
                    Expression::Identifier(id) => {
                        bindings.playwright_pages.get(id.name.as_str()).cloned()
                    }
                    _ => None,
                })
                .flatten()
        }),
    }
}

fn is_symbol_member(expr: &Expression<'_>) -> bool {
    no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr)
        .as_member_expression()
        .is_some_and(|member| {
            matches!(
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object()),
                Expression::Identifier(id) if id.name.as_str() == "Symbol"
            )
        })
}

fn classify_playwright_request_call(
    call: &CallExpression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<(PlaywrightCallKind, PlaywrightTestOrigin)> {
    let member = call.callee.as_member_expression()?;
    let origin = playwright_request_receiver_origin(member, bindings)?;
    if let Some(prop) = no_mistakes_ts_facts::ast::member_property_name(member) {
        let kind = match prop.as_ref() {
            "get" | "post" | "put" | "patch" | "delete" | "head" => {
                PlaywrightCallKind::Verb(prop.to_ascii_uppercase())
            }
            "fetch" => PlaywrightCallKind::Fetch,
            _ => return None,
        };
        return Some((kind, origin));
    }
    if let oxc_ast::ast::MemberExpression::ComputedMemberExpression(computed) = member {
        if is_symbol_member(&computed.expression) {
            return None;
        }
        return Some((PlaywrightCallKind::ComputedMethod, origin));
    }
    None
}

fn classify_playwright_url_arg(
    arguments: &oxc_allocator::Vec<'_, Argument<'_>>,
    bindings: &RouterBindings<'_>,
) -> PlaywrightRequestTarget {
    let Some(first) = arguments.first() else {
        return PlaywrightRequestTarget::Unreadable;
    };
    if matches!(first, Argument::SpreadElement(_)) {
        return PlaywrightRequestTarget::Unreadable;
    }
    let expr = first.as_expression().map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers);
    match expr {
        Some(Expression::StringLiteral(s)) => {
            classify_static_playwright_url(no_mistakes_ts_facts::ast::js_literal(s).as_ref())
        }
        Some(Expression::TemplateLiteral(tpl)) => classify_template_playwright_url(tpl, bindings),
        Some(Expression::BinaryExpression(bin)) if bin.operator == BinaryOperator::Addition => {
            let left = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&bin.left);
            let right = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&bin.right);
            match (left, right) {
                (Expression::Identifier(id), Expression::StringLiteral(s))
                    if bindings.playwright_base_urls.contains(id.name.as_str()) =>
                {
                    let tail = no_mistakes_ts_facts::ast::js_literal(s);
                    if tail.starts_with('/') && !tail.starts_with("//") {
                        PlaywrightRequestTarget::BaseUrlPrefixed(tail.into_owned())
                    } else {
                        PlaywrightRequestTarget::Unreadable
                    }
                }
                _ => PlaywrightRequestTarget::Unreadable,
            }
        }
        _ => PlaywrightRequestTarget::Unreadable,
    }
}

fn classify_static_playwright_url(raw: &str) -> PlaywrightRequestTarget {
    if raw.is_empty() {
        return PlaywrightRequestTarget::Unreadable;
    }
    if raw.starts_with("//") {
        return PlaywrightRequestTarget::AbsoluteUrl(raw.to_string());
    }
    if raw.starts_with('/') {
        return PlaywrightRequestTarget::RootRelative(raw.to_string());
    }
    match url::Url::parse(raw) {
        Ok(_) => PlaywrightRequestTarget::AbsoluteUrl(raw.to_string()),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            PlaywrightRequestTarget::Relative(raw.to_string())
        }
        Err(_) => PlaywrightRequestTarget::Unreadable,
    }
}

fn template_with_params(tpl: &TemplateLiteral<'_>, start: usize) -> String {
    let mut result = String::new();
    for (i, quasi) in tpl.quasis.iter().enumerate().skip(start) {
        if quasi.value.cooked.is_some() {
            result.push_str(no_mistakes_ts_facts::ast::template_quasi_text(quasi).as_ref());
        }
        if i < tpl.expressions.len() {
            result.push_str(":param");
        }
    }
    result
}

fn has_scheme_with_path(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .is_some_and(|rest| rest.contains('/'))
}

fn classify_template_playwright_url(
    tpl: &TemplateLiteral<'_>,
    bindings: &RouterBindings<'_>,
) -> PlaywrightRequestTarget {
    let Some(first_quasi) = tpl.quasis.first().filter(|q| q.value.cooked.is_some()) else {
        return PlaywrightRequestTarget::Unreadable;
    };
    let head = no_mistakes_ts_facts::ast::template_quasi_text(first_quasi);
    if tpl.expressions.is_empty() {
        return classify_static_playwright_url(head.as_ref());
    }
    if head.is_empty() {
        let first_expr = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&tpl.expressions[0]);
        let is_base_url = matches!(
            first_expr,
            Expression::Identifier(id) if bindings.playwright_base_urls.contains(id.name.as_str())
        );
        if !is_base_url {
            return PlaywrightRequestTarget::Unreadable;
        }
        let Some(next) = tpl.quasis.get(1).filter(|q| q.value.cooked.is_some()) else {
            return PlaywrightRequestTarget::Unreadable;
        };
        let next_text = no_mistakes_ts_facts::ast::template_quasi_text(next);
        if next_text.is_empty() && tpl.expressions.len() == 1 {
            return PlaywrightRequestTarget::BaseUrlPrefixed("/".to_string());
        }
        return if next_text.starts_with('/') && !next_text.starts_with("//") {
            let tail = normalize_next_pathname_pattern(&template_with_params(tpl, 1));
            PlaywrightRequestTarget::BaseUrlPrefixed(tail)
        } else {
            PlaywrightRequestTarget::Unreadable
        };
    }
    let raw = template_with_params(tpl, 0);
    if let Some(rest) = head.strip_prefix("//") {
        return if rest.contains('/') {
            PlaywrightRequestTarget::AbsoluteUrl(raw)
        } else {
            PlaywrightRequestTarget::Unreadable
        };
    }
    if head.starts_with('/') {
        return PlaywrightRequestTarget::RootRelative(normalize_next_pathname_pattern(&raw));
    }
    let lower_head = head.to_ascii_lowercase();
    if lower_head.starts_with("http://") || lower_head.starts_with("https://") {
        return if has_scheme_with_path(&head) {
            PlaywrightRequestTarget::AbsoluteUrl(raw)
        } else {
            PlaywrightRequestTarget::Unreadable
        };
    }
    match url::Url::parse(&head) {
        Ok(_) => PlaywrightRequestTarget::AbsoluteUrl(raw),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            PlaywrightRequestTarget::Relative(normalize_next_pathname_pattern(&raw))
        }
        Err(_) => PlaywrightRequestTarget::Unreadable,
    }
}
