//! npm range match between a dependency and the workspace package it names.
//!
//! `nodejs-semver` reads the npm range grammar. The `semver` crate reads
//! Cargo's, where a bare `1.2.3` means `^1.2.3` and `^v1.0.0` is an error.

use nodejs_semver::{Range, Version};

/// Whether `version` satisfies the npm `range`, so npm, Yarn or pnpm
/// `linkWorkspacePackages` links the workspace package. `*` accepts every
/// version, also a prerelease or a short one such as `1.0`, as workspace
/// linking does. Tags, URLs and other text that is not a range never match.
pub(super) fn version_satisfies(range: &str, version: &str) -> bool {
    let (range, version) = (range.trim(), version.trim());
    if range == version || matches!(range, "*" | "x" | "X") {
        return true;
    }
    let Ok(version) = Version::parse(version) else {
        return false;
    };
    Range::parse(range).is_ok_and(|range| range.satisfies(&version))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
