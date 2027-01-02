pub(crate) fn is_wildcard_http_method(method: &str) -> bool {
    let trimmed = method.trim();
    trimmed.is_empty()
        || trimmed == "*"
        || trimmed.eq_ignore_ascii_case("ALL")
        || trimmed.eq_ignore_ascii_case("ANY")
        || trimmed.eq_ignore_ascii_case("USE")
        || trimmed.eq_ignore_ascii_case("UNKNOWN")
}

pub(crate) fn call_method_matches_route(
    call_method: Option<&str>,
    route_method: &str,
    implicit_head: bool,
    explicit_head_exists: bool,
) -> bool {
    let Some(call) = call_method.map(str::trim) else {
        return true;
    };
    is_wildcard_http_method(call)
        || is_wildcard_http_method(route_method)
        || call.eq_ignore_ascii_case(route_method.trim())
        || (!explicit_head_exists
            && implicit_head
            && call.eq_ignore_ascii_case("HEAD")
            && route_method.trim().eq_ignore_ascii_case("GET"))
}

pub(crate) fn methods_compatible(
    call_method: &str,
    route_method: &str,
    implicit_head: bool,
) -> bool {
    call_method_matches_route(Some(call_method), route_method, implicit_head, false)
}

pub(crate) fn is_method_match_uncertain(call_method: Option<&str>, route_method: &str) -> bool {
    call_method.is_none_or(is_wildcard_http_method) && !is_wildcard_http_method(route_method)
}
