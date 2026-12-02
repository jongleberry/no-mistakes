use crate::codebase::ci_graph::glob::{
    normalize_github_glob, selected_by as eval_selected_by, split_negation,
};
use globset::{GlobBuilder, GlobMatcher};
use serde_yaml::Value;

pub(super) struct CompiledGlob {
    negate: bool,
    matcher: GlobMatcher,
}

pub(super) fn compile_pattern_sequence(raw: &Value) -> Result<Vec<CompiledGlob>, String> {
    let Some(items) = raw.as_sequence() else {
        return Err("is not a sequence of path filter patterns.".to_string());
    };
    let mut globs = Vec::with_capacity(items.len());
    for item in items {
        let Some(pattern) = item.as_str() else {
            return Err("contains a non-string pattern.".to_string());
        };
        if pattern.contains("${{") {
            return Err(format!("contains dynamic expression `{pattern}`."));
        }
        if has_unescaped_brace(pattern) {
            return Err(format!("uses unsupported brace syntax `{pattern}`."));
        }
        if has_extglob(pattern) {
            return Err(format!("uses unsupported extglob syntax `{pattern}`."));
        }
        if has_github_quantifier(pattern) {
            return Err(format!(
                "uses GitHub `?` or `+` quantifiers in `{pattern}`, which this check does not evaluate."
            ));
        }
        if has_embedded_globstar(pattern) {
            return Err(format!(
                "uses embedded `**` in `{pattern}`, which this check does not evaluate."
            ));
        }
        let (negate, body) = split_negation(pattern);
        let body = body.strip_prefix("./").unwrap_or(body);
        if body.is_empty() {
            return Err(format!("contains empty pattern `{pattern}`."));
        }
        let normalized = normalize_github_glob(body);
        let glob = GlobBuilder::new(&normalized)
            .literal_separator(true)
            .backslash_escape(true)
            .build()
            .map_err(|err| format!("contains invalid glob `{pattern}` ({err})."))?;
        globs.push(CompiledGlob {
            negate,
            matcher: glob.compile_matcher(),
        });
    }
    Ok(globs)
}

pub(super) fn selected_by(globs: &[CompiledGlob], path: &str) -> bool {
    eval_selected_by(globs, path, |glob| (&glob.matcher, glob.negate))
}

fn has_unescaped_brace(pattern: &str) -> bool {
    let mut escaped = false;
    let mut class = false;
    for ch in pattern.chars() {
        if !escaped {
            match ch {
                '[' => class = true,
                ']' => class = false,
                '{' | '}' if !class => return true,
                _ => {}
            }
        }
        escaped = !class && !escaped && ch == '\\';
    }
    false
}

fn has_extglob(pattern: &str) -> bool {
    ["+(", "?(", "!(", "@(", "*("]
        .iter()
        .any(|marker| pattern.contains(marker))
}

fn has_github_quantifier(pattern: &str) -> bool {
    let mut class = false;
    for ch in pattern.chars() {
        match ch {
            '[' if !class => class = true,
            ']' if class => class = false,
            '?' | '+' if !class => return true,
            _ => {}
        }
    }
    false
}

fn has_embedded_globstar(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'*' && bytes[index + 1] == b'*' {
            let before_boundary = index == 0 || bytes[index - 1] == b'/';
            let after = index + 2;
            let after_boundary = after >= bytes.len() || bytes[after] == b'/';
            if !before_boundary && !after_boundary {
                return true;
            }
            index += 2;
            continue;
        }
        index += 1;
    }
    false
}

pub(super) fn find_top_key_line(source: &str, key: &str) -> Option<usize> {
    source.lines().enumerate().find_map(|(idx, line)| {
        if line.starts_with([' ', '\t', '#']) {
            return None;
        }
        let (raw_key, _) = line.split_once(':')?;
        let clean = raw_key.trim().trim_matches(['\'', '"']);
        (clean == key).then_some(idx + 1)
    })
}

pub(super) fn find_key_line_after(source: &str, start_line: usize, key: &str) -> Option<usize> {
    source
        .lines()
        .enumerate()
        .skip(start_line.saturating_sub(1))
        .find_map(|(idx, line)| {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                return None;
            }
            let (raw_key, _) = trimmed.split_once(':')?;
            let clean = raw_key.trim().trim_matches(['\'', '"']);
            (clean == key).then_some(idx + 1)
        })
}
