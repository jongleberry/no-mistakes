pub(in crate::download_integrity::words) fn is_braced_variadic(
    expansion: &str,
    prefix: &str,
) -> bool {
    let Some(body) = expansion
        .strip_prefix("${")
        .and_then(|body| body.strip_suffix('}'))
    else {
        return false;
    };
    let operator = if let Some(operator) = body.strip_prefix('@') {
        operator
    } else {
        let Some((name, operator)) = body.split_once("[@]") else {
            return false;
        };
        let name = name.strip_prefix('!').unwrap_or(name);
        if name.is_empty()
            || !name
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
        {
            return false;
        }
        operator
    };
    let alternate = operator
        .strip_prefix(":+")
        .or_else(|| operator.strip_prefix('+'));
    // A literal prefix keeps the word present if the alternate is omitted.
    !alternate.is_some_and(|value| {
        !prefix.is_empty()
            && prefix
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b"-_.:/".contains(&ch))
            && !value.contains(['$', '`', '\\', '"', '\''])
    })
}
