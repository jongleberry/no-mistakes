use globset::GlobMatcher;

/// Split a leading `!` negation marker from a GitHub path-filter glob.
pub(crate) fn split_negation(pattern: &str) -> (bool, &str) {
    match pattern.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    }
}

/// globset requires `**` to occupy a whole path segment, but GitHub's path
/// syntax allows forms like `**.js` (match `.js` files anywhere). Rewrite a
/// `**` that is immediately followed by a non-`/` character to `**/*` so the
/// filter is honored instead of silently dropped.
pub(crate) fn normalize_github_glob(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 2);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*' && chars.get(i + 1) == Some(&'*') {
            out.push_str("**");
            i += 2;
            if matches!(chars.get(i), Some(c) if *c != '/') {
                out.push_str("/*");
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// gitignore-style ordered evaluation: positive patterns select a path, `!`
/// patterns deselect it, last match wins.
pub(crate) fn selected_by<T>(
    globs: &[T],
    path: &str,
    mut matcher_and_negate: impl FnMut(&T) -> (&GlobMatcher, bool),
) -> bool {
    let mut selected = false;
    for glob in globs {
        let (matcher, negate) = matcher_and_negate(glob);
        if matcher.is_match(path) {
            selected = !negate;
        }
    }
    selected
}
