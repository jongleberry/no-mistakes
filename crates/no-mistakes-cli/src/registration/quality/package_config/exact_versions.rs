use anyhow::Result;
use no_mistakes_core::codebase::rules::manifest_analysis::ClassifiedFinding;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_quality::package_json_no_exact_versions::RULE_ID;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod effort;
mod scan;

pub(crate) use effort::diagnostics_with_files_and_sources;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    allowed_packages: Vec<AllowedManifestPackages>,
    exclude_paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AllowedManifestPackages {
    manifest: String,
    packages: BTreeSet<String>,
}

pub(crate) struct PreparedOptions {
    allowed_packages: BTreeMap<String, BTreeSet<String>>,
    exclude_paths: no_mistakes_core::codebase::rules::path_filter::GlobMatcher,
}

impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        self.prepare().map(drop)
    }

    fn prepare(&self) -> Result<PreparedOptions> {
        let mut allowed_packages = BTreeMap::new();
        for entry in &self.allowed_packages {
            let raw_manifest = &entry.manifest;
            let manifest = RepoPath::parse(raw_manifest).map_err(|error| {
                anyhow::anyhow!(
                    "{RULE_ID}: options.allowedPackages manifest `{raw_manifest}` is not a repository-relative path: {error}"
                )
            })?;
            if manifest.file_name() != Some("package.json") {
                anyhow::bail!(
                    "{RULE_ID}: options.allowedPackages manifest `{raw_manifest}` must name a package.json file"
                );
            }
            if entry.packages.is_empty() || entry.packages.iter().any(|name| name.trim().is_empty())
            {
                anyhow::bail!(
                    "{RULE_ID}: options.allowedPackages for `{raw_manifest}` must contain non-empty package names"
                );
            }
            if allowed_packages
                .insert(manifest.into_string(), entry.packages.clone())
                .is_some()
            {
                anyhow::bail!(
                    "{RULE_ID}: options.allowedPackages manifest `{raw_manifest}` duplicates another entry after normalization"
                );
            }
        }
        if self
            .exclude_paths
            .iter()
            .any(|pattern| pattern.trim().is_empty())
        {
            anyhow::bail!("{RULE_ID}: options.excludePaths must not contain an empty pattern");
        }
        let exclude_paths = no_mistakes_core::codebase::rules::path_filter::GlobMatcher::new(
            &self.exclude_paths,
            &format!("rule `{RULE_ID}` options.excludePaths"),
        )?;
        Ok(PreparedOptions {
            allowed_packages,
            exclude_paths,
        })
    }
}

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, config, &files, &sources, false)
        .map(|output| output.findings)
}
