use super::GoModError;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// Parses one `go.mod` `replace` body (after stripping the `replace` keyword and comment).
/// Returns `Ok(Some(path))` when the replacement targets a local directory path,
/// `Ok(None)` when it targets a module version, or `Err(GoModError)` if malformed.
pub(super) fn parse_replacement(line: &str) -> Result<Option<String>, GoModError> {
    static REPLACEMENT: OnceLock<Regex> = OnceLock::new();
    let regex = REPLACEMENT.get_or_init(|| {
        let atom = r#""(?:[^"\\]|\\.)*"|`[^`]*`|[^\s"`()\[\]{},]+"#;
        let operands = format!(r"({atom})(?:\s+({atom}))?");
        Regex::new(&format!(r"^{operands}\s+=>\s+{operands}$")).expect("Go module replacement")
    });
    let parts = regex.captures(line).ok_or(GoModError)?;
    if parts
        .iter()
        .skip(1)
        .flatten()
        .any(|part| part.as_str() == "=>")
    {
        return Err(GoModError);
    }
    if parts.get(4).is_some() {
        return Ok(None);
    }
    let raw = parts.get(3).ok_or(GoModError)?.as_str();
    let target = decode_target(raw)?;
    Ok(is_local_replace_path(&target).then_some(target))
}

fn decode_target(raw: &str) -> Result<String, GoModError> {
    if raw.starts_with('"') {
        return serde_json::from_str(raw).map_err(|_| GoModError);
    }
    if let Some(inner) = raw
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
    {
        return Ok(inner.to_string());
    }
    Ok(raw.to_string())
}

fn is_local_replace_path(target: &str) -> bool {
    target == "."
        || target == ".."
        || target.starts_with("./")
        || target.starts_with("../")
        || target.starts_with(".\\")
        || target.starts_with("..\\")
        || Path::new(target).is_absolute()
}

#[cfg(test)]
#[path = "gomod_replace_tests.rs"]
mod tests;
