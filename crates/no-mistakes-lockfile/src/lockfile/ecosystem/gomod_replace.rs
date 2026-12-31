use super::GoModError;
use no_mistakes_invocation::go_path::{decode_go_path, is_local_replace_path};
use regex::Regex;
use std::sync::OnceLock;

/// Local `replace` targets extracted from one `go.mod` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoModLocalReplaces {
    pub targets: Vec<String>,
    pub has_unreadable_replace: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ParsedReplacement {
    Remote,
    Local(String),
    UnreadableLocal,
}

/// Parses one `go.mod` `replace` body (after stripping the `replace` keyword and comment).
pub(super) fn parse_replacement(line: &str) -> Result<ParsedReplacement, GoModError> {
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
        return Ok(ParsedReplacement::Remote);
    }
    let raw = parts.get(3).ok_or(GoModError)?.as_str();
    let Some(target) = decode_go_path(raw) else {
        return Ok(ParsedReplacement::UnreadableLocal);
    };
    Ok(if is_local_replace_path(&target) {
        ParsedReplacement::Local(target)
    } else {
        ParsedReplacement::Remote
    })
}

pub(super) fn record_replacement(
    line: &str,
    out: Option<&mut GoModLocalReplaces>,
) -> Result<(), GoModError> {
    let parsed = parse_replacement(line)?;
    if let Some(replaces) = out {
        match parsed {
            ParsedReplacement::Local(target) => replaces.targets.push(target),
            ParsedReplacement::UnreadableLocal => replaces.has_unreadable_replace = true,
            ParsedReplacement::Remote => {}
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "gomod_replace_tests.rs"]
mod tests;
