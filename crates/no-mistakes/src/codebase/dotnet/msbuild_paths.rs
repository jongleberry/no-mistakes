use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum GetPathResolution {
    Found(PathBuf),
    NotFound,
    Unresolvable,
}

pub(super) fn has_msbuild_expression(value: &str) -> bool {
    value.contains("$(") || value.contains("@(") || value.contains("%(")
}

pub(super) fn resolve_msbuild_dir_expression(
    current_dir: &Path,
    project_dir: Option<&Path>,
    raw: &str,
) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, "$(MSBuildThisFileDirectory)") {
        return resolve_base_and_rest(current_dir, rest);
    }
    if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, "$(MSBuildProjectDirectory)") {
        return resolve_base_and_rest(project_dir?, rest);
    }
    if has_msbuild_expression(trimmed) {
        return None;
    }
    Some(super::resolve_msbuild_path(current_dir, trimmed))
}

fn resolve_base_and_rest(base: &Path, rest: &str) -> Option<PathBuf> {
    let rest = rest.trim_start_matches(['/', '\\']);
    if has_msbuild_expression(rest) {
        return None;
    }
    if rest.is_empty() {
        Some(super::normalize_path(base))
    } else {
        Some(super::resolve_msbuild_path(base, rest))
    }
}

pub(super) fn resolve_get_path_of_file_above(
    current: &Path,
    expr: &str,
    project_dir: Option<&Path>,
    is_visible: impl Fn(&Path) -> bool,
) -> Option<GetPathResolution> {
    let trimmed = expr.trim();
    if !trimmed.to_ascii_lowercase().contains("getpathoffileabove") {
        return None;
    }
    let Some(args_str) = extract_get_path_call_args(trimmed) else {
        return Some(GetPathResolution::Unresolvable);
    };
    let Some(args) = split_msbuild_args(args_str) else {
        return Some(GetPathResolution::Unresolvable);
    };
    if args.is_empty() || args.len() > 2 {
        return Some(GetPathResolution::Unresolvable);
    }
    let file_name = unquote_arg(args[0]);
    if file_name.is_empty() || has_msbuild_expression(file_name) {
        return Some(GetPathResolution::Unresolvable);
    }
    let Some(current_dir) = current.parent() else {
        return Some(GetPathResolution::Unresolvable);
    };
    let start_dir = if let Some(raw_start) = args.get(1) {
        let Some(resolved) =
            resolve_msbuild_dir_expression(current_dir, project_dir, unquote_arg(raw_start))
        else {
            return Some(GetPathResolution::Unresolvable);
        };
        resolved
    } else {
        super::normalize_path(current_dir)
    };
    let found = start_dir
        .ancestors()
        .map(|dir| super::resolve_msbuild_path(dir, file_name))
        .find(|candidate| candidate != current && is_visible(candidate.as_path()));
    Some(match found {
        Some(path) => GetPathResolution::Found(path),
        None => GetPathResolution::NotFound,
    })
}

fn extract_get_path_call_args(expr: &str) -> Option<&str> {
    let inner = expr.strip_prefix("$(")?.trim_start();
    let after_fn = strip_prefix_ignore_ascii_case(inner, "[MSBuild]::GetPathOfFileAbove")?;
    let after_open = after_fn.trim_start().strip_prefix('(')?;
    let (args, after_call) = take_until_closing_paren(after_open)?;
    let after_outer = after_call.trim_start().strip_prefix(')')?;
    after_outer.trim().is_empty().then_some(args)
}

fn take_until_closing_paren(input: &str) -> Option<(&str, &str)> {
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for (idx, ch) in input.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' if depth == 0 => {
                let rest = input[idx..].strip_prefix(')')?;
                return Some((&input[..idx], rest));
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn split_msbuild_args(input: &str) -> Option<Vec<&str>> {
    let mut args = Vec::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                args.push(input[start..idx].trim());
                let after = input[idx..].strip_prefix(',')?;
                start = input.len() - after.len();
            }
            _ => {}
        }
    }
    if quote.is_some() || depth != 0 {
        return None;
    }
    let tail = input[start..].trim();
    if !tail.is_empty() || !args.is_empty() {
        args.push(tail);
    }
    Some(args)
}

fn unquote_arg(raw: &str) -> &str {
    let trimmed = raw.trim();
    for quote in ['\'', '"'] {
        if let Some(inner) = trimmed
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.trim();
        }
    }
    trimmed
}

fn strip_prefix_ignore_ascii_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then_some(&input[prefix.len()..])
}

pub(crate) fn resolve_msbuild_path(base: &Path, raw: &str) -> PathBuf {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    let slash_path = Path::new(&slash);
    if slash_path.is_absolute() {
        return super::normalize_path(slash_path);
    }
    super::normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
        base, &slash,
    ))
}
