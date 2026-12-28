use anyhow::{bail, Result};
use no_mistakes_rule_kernel::config::rules::StringOrList;
use serde::Deserialize;

pub use no_mistakes_testing_engine::ids::TEST_NO_LIVE_REPOSITORY_SCAN as RULE_ID;

/// Segments that mark a path as bounded fixture input.
pub const DEFAULT_FIXTURE_DIRS: &[&str] = &["fixtures", "__fixtures__"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Typescript,
    Rust,
    Go,
    Csharp,
    Swift,
}

impl Language {
    pub fn is_native(self) -> bool {
        !matches!(self, Self::Typescript)
    }

    pub fn extension(self) -> Option<&'static str> {
        match self {
            Self::Typescript => None,
            Self::Rust => Some("rs"),
            Self::Go => Some("go"),
            Self::Csharp => Some("cs"),
            Self::Swift => Some("swift"),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub language: Language,
    /// `forbidden-calls` root selectors. Omitted selects every Vitest project.
    pub roots: Option<serde_yaml::Value>,
    pub exclude_roots: Option<StringOrList>,
    /// Path segments that mark bounded fixture input. Replaces the defaults.
    pub fixture_dirs: Option<Vec<String>>,
    /// Extra enumerating imports, in addition to the built-in `fs` and glob set.
    pub enumerators: Vec<Enumerator>,
    pub unresolved_root: UnresolvedRoot,
    /// Shipped asset trees that production code legitimately reads at runtime.
    pub runtime_assets: Vec<RuntimeAsset>,
    /// Analyzer commands tests must not run against the live repository.
    pub analyzers: Vec<AnalyzerCommand>,
    /// Rust analysis functions/methods tests must not invoke with checkout root.
    pub entrypoints: Vec<String>,
    /// Repo-relative JSON baseline file for Rust mode (shrink-only).
    pub baseline_file: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeAsset {
    /// Repository-relative directory; a read at or under it is a runtime asset read.
    pub root: String,
    /// Why the tree is shipped input rather than a policy surface.
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalyzerCommand {
    /// Executable name. A path matches by its basename, including `node_modules/.bin`.
    pub command: String,
    /// Leading arguments that identify the analyzer. Extra arguments may follow.
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Enumerator {
    pub module: String,
    /// Omitted matches every export of `module`.
    pub export: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnresolvedRoot {
    #[default]
    Advise,
    Report,
}

impl Options {
    pub fn fixture_dirs(&self) -> Vec<&str> {
        self.fixture_dirs.as_ref().map_or_else(
            || DEFAULT_FIXTURE_DIRS.to_vec(),
            |dirs| dirs.iter().map(String::as_str).collect(),
        )
    }

    pub fn validate(&self) -> Result<()> {
        let empty = |value: &str| value.trim().is_empty() || value.contains(['/', '\\']);
        if let Some(dirs) = &self.fixture_dirs {
            if dirs.is_empty() || dirs.iter().any(|dir| empty(dir)) {
                bail!("{RULE_ID}: fixtureDirs must list path segments without separators");
            }
        }
        if self.enumerators.iter().any(|e| {
            e.module.trim().is_empty() || e.export.as_deref().is_some_and(|x| x.trim().is_empty())
        }) {
            bail!("{RULE_ID}: enumerators require a non-empty module and export");
        }
        for asset in &self.runtime_assets {
            let segments = || {
                asset
                    .root
                    .split('/')
                    .filter(|part| !part.is_empty() && *part != ".")
            };
            if asset.reason.trim().is_empty()
                || asset.root.contains('\\')
                || asset.root.starts_with('/')
                || segments().next().is_none()
                || segments().any(|part| part == "..")
            {
                bail!("{RULE_ID}: runtimeAssets entries need a relative `root` without `..` and a non-empty `reason`");
            }
        }
        let command_name = |command: &str| {
            !command.is_empty()
                && !command.contains(['/', '\\', ' '])
                && command.chars().all(|c| c.is_ascii_graphic())
        };
        if self.analyzers.iter().any(|analyzer| {
            !command_name(&analyzer.command) || analyzer.args.iter().any(String::is_empty)
        }) {
            bail!("{RULE_ID}: analyzers entries need a command name without separators and non-empty leading arguments");
        }
        if self
            .baseline_file
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            bail!("{RULE_ID}: baselineFile must not be blank");
        }
        if self.language == Language::Typescript
            && (!self.entrypoints.is_empty() || self.baseline_file.is_some())
        {
            bail!("{RULE_ID}: entrypoints and baselineFile require a native language");
        }
        if self.language.is_native() {
            if self.roots.is_some()
                || self.exclude_roots.is_some()
                || !self.enumerators.is_empty()
                || !self.runtime_assets.is_empty()
            {
                bail!("{RULE_ID}: native languages do not support roots, excludeRoots, enumerators, or runtimeAssets");
            }
            if self.language != Language::Rust && !self.entrypoints.is_empty() {
                bail!("{RULE_ID}: entrypoints requires language `rust`");
            }
            if !self.entrypoints.iter().all(|e| valid_rust_entrypoint(e)) {
                bail!("{RULE_ID}: entrypoints entries must be Rust identifiers or :: paths");
            }
        }
        Ok(())
    }
}

fn valid_rust_entrypoint(entry: &str) -> bool {
    !entry.is_empty()
        && entry.split("::").all(|seg| {
            let mut chars = seg.chars();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod tests;
