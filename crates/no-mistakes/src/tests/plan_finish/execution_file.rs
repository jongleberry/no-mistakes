/// Grouped test files are literal paths. Playwright's positional selector
/// escapes regex syntax, including literal backslashes, one character at a time.
pub(super) fn path<'a>(runner: &str, selector: Option<&'a mut String>, file: &'a str) -> &'a str {
    match (runner, selector) {
        ("vitest" | "jest", Some(path)) => path,
        ("playwright", Some(path)) => {
            // narrow_filters wraps colliding relative paths after escaping them.
            if path.starts_with('/') && path.ends_with('$') {
                path.pop();
                path.remove(0);
            }
            let mut escaped = false;
            path.retain(|ch| {
                escaped = !escaped && ch == '\\';
                !escaped
            });
            path
        }
        _ => file,
    }
}
