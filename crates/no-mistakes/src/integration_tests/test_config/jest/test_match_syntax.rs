use crate::codebase::glob_normalize;
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

pub(super) fn is_applicable_jest_negation(inner: &str) -> bool {
    // Jest matches testMatch against full absolute file paths and only expands
    // `<rootDir>` at index 0 (not after `!`), so relative paths, `!<rootDir>/`,
    // and trailing directory slashes match nothing in Jest.
    !inner.ends_with('/') && (inner == "**" || inner.starts_with("**/"))
}

pub(super) fn has_unsupported_glob_syntax(pattern: &str) -> bool {
    if pattern.contains('\\')
        || ["?(", "+(", "@(", "*(", "!("]
            .iter()
            .any(|tok| pattern.contains(tok))
    {
        return true;
    }
    let bytes = pattern.as_bytes();
    let mut brace_depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                brace_depth += 1;
                if brace_depth > 1 {
                    return true;
                }
            }
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'.' if brace_depth > 0 && bytes.get(i + 1) == Some(&b'.') => return true,
            b'[' => {
                if matches!(bytes.get(i + 1), Some(b'!' | b'^') | None) {
                    return true;
                }
                let rest = &pattern[i + 1..];
                let Some(close) = rest.find(']') else {
                    return true;
                };
                if rest[..close].contains("[:") {
                    return true;
                }
                i += close + 1;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

pub(super) fn build_literal_separator_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(
            GlobBuilder::new(&glob_normalize::normalize(pattern))
                .literal_separator(true)
                .build()?,
        );
    }
    Ok(builder.build()?)
}
