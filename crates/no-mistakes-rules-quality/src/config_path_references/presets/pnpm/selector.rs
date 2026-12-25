use regex::Regex;
use std::sync::LazyLock;

/// `name{dir}[ref]`, where `name` and `[ref]` are optional.
static BRACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[^.{}\[\]][^{}\[\]]*)?\{([^}]+)\}(?:\[[^\]]+\])?$")
        .expect("pnpm selector pattern is valid")
});

pub(super) enum Target<'a> {
    Path(&'a str),
    Dynamic,
    Ignore,
}

/// Classifies a pnpm selector, parsed in pnpm's own order: the `...` and `^`
/// markers, then a location, then `{dir}`. A selector that starts with `./` is
/// a path as a whole, so `[ref]` stays part of it. For a braced selector, only
/// `$` or a backtick inside `{dir}` makes it dynamic.
pub(super) fn classify(selector: &str, dynamic: bool, unquoted_brace: bool) -> Target<'_> {
    if selector.starts_with('!') {
        return Target::Ignore;
    }
    let core = strip_graph_markers(selector);
    if core.starts_with("./") {
        if dynamic {
            Target::Dynamic
        } else {
            static_target(core)
        }
    } else if let Some(dir) = BRACED.captures(core).and_then(|captures| {
        let dir = captures.get(1)?;
        let prefix = &core[..dir.start() - 1];
        (!prefix.ends_with('$')).then_some(dir.as_str())
    }) {
        if unquoted_brace && is_shell_brace_expansion(dir) {
            Target::Ignore
        } else if dir.contains(['$', '`']) {
            Target::Dynamic
        } else {
            static_target(dir)
        }
    } else if dynamic && has_folder_brace(core) {
        Target::Dynamic
    } else {
        Target::Ignore
    }
}

fn is_shell_brace_expansion(inner: &str) -> bool {
    inner.contains(',') || inner.contains("..")
}

fn strip_graph_markers(selector: &str) -> &str {
    let selector = selector
        .strip_suffix("...")
        .map_or(selector, |rest| rest.strip_suffix('^').unwrap_or(rest));
    selector
        .strip_prefix("...")
        .map_or(selector, |rest| rest.strip_prefix('^').unwrap_or(rest))
}

fn static_target(path: &str) -> Target<'_> {
    let is_root = matches!(path, "." | "./");
    let is_outside = path.starts_with('/') || path.split('/').next() == Some("..");
    if is_root || is_outside {
        Target::Ignore
    } else {
        Target::Path(path)
    }
}

fn has_folder_brace(selector: &str) -> bool {
    let mut chars = selector.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '$' && chars.peek() == Some(&'{') {
            chars.next();
            let mut depth = 1usize;
            for inner in chars.by_ref() {
                match inner {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        } else if ch == '{' {
            return true;
        }
    }
    false
}
