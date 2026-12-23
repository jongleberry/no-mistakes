//! npm range match between a dependency and the workspace package it names.

use semver::{Comparator, Op, Version, VersionReq};

const OPERATORS: [&str; 7] = [">=", "<=", ">", "<", "=", "^", "~"];

/// Whether `version` satisfies the npm `range`, so npm, Yarn or pnpm
/// `linkWorkspacePackages` links the workspace package. `*` also accepts a
/// prerelease, as workspace linking does. Tags, URLs and other text that is
/// not a range never match.
pub(super) fn version_satisfies(range: &str, version: &str) -> bool {
    let (range, version) = (range.trim(), version.trim());
    if range == version {
        return true;
    }
    let Ok(version) = Version::parse(version) else {
        return false;
    };
    is_any(range)
        || range
            .split("||")
            .filter_map(clause)
            .any(|clause| clause.matches(&version))
}

fn is_any(token: &str) -> bool {
    matches!(token, "*" | "x" | "X")
}

fn clause(text: &str) -> Option<VersionReq> {
    let text = text.trim();
    if let Some((low, high)) = text.split_once(" - ") {
        return Some(VersionReq {
            comparators: vec![
                comparator(&format!(">={}", low.trim()))?,
                comparator(&format!("<={}", high.trim()))?,
            ],
        });
    }
    let mut comparators = Vec::new();
    let mut tokens = text.split_whitespace();
    while let Some(token) = tokens.next() {
        if is_any(token) {
            continue;
        }
        comparators.push(if OPERATORS.contains(&token) {
            comparator(&format!("{token}{}", tokens.next()?))?
        } else {
            comparator(token)?
        });
    }
    Some(VersionReq { comparators })
}

/// Cargo reads a bare `1.2.3` as `^1.2.3`; npm reads it as exactly `1.2.3`.
fn comparator(text: &str) -> Option<Comparator> {
    let mut comparator = Comparator::parse(text).ok()?;
    if comparator.op == Op::Caret && !text.starts_with('^') {
        comparator.op = Op::Exact;
    }
    Some(comparator)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
