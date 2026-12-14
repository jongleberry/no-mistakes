use crate::config::v2::schema::StringOrList;
use anyhow::{bail, Result};
use serde::Deserialize;

use super::RULE_ID;
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::config::v2::NoMistakesConfig;

pub fn has_typescript_application(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        rule.try_rule_options::<Options>()
            .ok()
            .is_none_or(|opts| opts.language == Language::Typescript)
    })
}

pub fn has_rust_application(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        matches!(
            rule.try_rule_options::<Options>(),
            Ok(opts) if opts.language == Language::Rust
        )
    })
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    has_typescript_application(config).then(|| {
        let mut plan = GraphBuildPlan::imports_and_workspace();
        plan.calls = true;
        plan.value_import_selectors = true;
        plan
    })
}

/// True when an application selects Vitest roots, so the catalog must be prepared.
pub fn vitest_roots_configured(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).iter().any(|application| {
        if application.options.get("language").and_then(serde_yaml::Value::as_str) == Some("rust") {
            return false;
        }
        application
            .options
            .get("roots")
            .and_then(serde_yaml::Value::as_sequence)
            .is_none_or(|roots| roots.iter().any(|root| root.get("vitest").is_some()))
    })
}

/// Segments that mark a path as bounded fixture input.
pub(super) const DEFAULT_FIXTURE_DIRS: &[&str] = &["fixtures", "__fixtures__"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::codebase::rules) enum Language {
    #[default]
    Typescript,
    Rust,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    pub(super) language: Language,
    /// `forbidden-calls` root selectors. Omitted selects every Vitest project.
    pub(super) roots: Option<serde_yaml::Value>,
    pub(super) exclude_roots: Option<StringOrList>,
    /// Path segments that mark bounded fixture input. Replaces the defaults.
    pub(super) fixture_dirs: Option<Vec<String>>,
    /// Extra enumerating imports, in addition to the built-in `fs` and glob set.
    pub(super) enumerators: Vec<Enumerator>,
    pub(super) unresolved_root: UnresolvedRoot,
    /// Shipped asset trees that production code legitimately reads at runtime.
    pub(super) runtime_assets: Vec<RuntimeAsset>,
    /// Analyzer commands tests must not run against the live repository.
    pub(super) analyzers: Vec<AnalyzerCommand>,
    /// Rust analysis functions/methods tests must not invoke with checkout root.
    pub(super) entrypoints: Vec<String>,
    /// Repo-relative JSON baseline file for Rust mode (shrink-only).
    pub(super) baseline_file: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RuntimeAsset {
    /// Repository-relative directory; a read at or under it is a runtime asset read.
    pub(super) root: String,
    /// Why the tree is shipped input rather than a policy surface.
    pub(super) reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AnalyzerCommand {
    /// Executable name. A path matches by its basename, including `node_modules/.bin`.
    pub(super) command: String,
    /// Leading arguments that identify the analyzer. Extra arguments may follow.
    #[serde(default)]
    pub(super) args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Enumerator {
    pub(super) module: String,
    /// Omitted matches every export of `module`.
    pub(super) export: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum UnresolvedRoot {
    #[default]
    Advise,
    Report,
}

impl Options {
    pub(super) fn fixture_dirs(&self) -> Vec<&str> {
        self.fixture_dirs.as_ref().map_or_else(
            || DEFAULT_FIXTURE_DIRS.to_vec(),
            |dirs| dirs.iter().map(String::as_str).collect(),
        )
    }

    pub(in crate::codebase::rules) fn validate(&self) -> Result<()> {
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
            bail!("{RULE_ID}: entrypoints and baselineFile require language `rust`");
        }
        if self.language == Language::Rust {
            if self.roots.is_some()
                || self.exclude_roots.is_some()
                || !self.enumerators.is_empty()
                || !self.runtime_assets.is_empty()
            {
                bail!("{RULE_ID}: language `rust` does not support roots, excludeRoots, enumerators, or runtimeAssets");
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
            chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}
