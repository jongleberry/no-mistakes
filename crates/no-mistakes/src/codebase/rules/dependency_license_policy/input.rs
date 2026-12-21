use super::findings::unanalyzable_finding;
use super::options::LicenseInputFormat;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

mod cyclonedx;
mod npm_query;
mod pnpm;
mod yarn_table;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PackageLicense {
    pub(super) name: String,
    pub(super) versions: Vec<String>,
    pub(super) raw_license: String,
}

pub(super) struct RawEntry {
    pub(super) name: String,
    pub(super) versions: Vec<String>,
    pub(super) raw_license: String,
}

pub(super) fn load_packages(
    path: &Path,
    rel: &str,
    format: LicenseInputFormat,
    sources: &SourceStore,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) -> Option<Vec<PackageLicense>> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            let hint = generation_hint(format, rel);
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    1,
                    format!("could not read license report ({error}); {hint}"),
                ),
            );
            return None;
        }
    };
    let parsed = match format {
        LicenseInputFormat::Pnpm => pnpm::parse(&source),
        LicenseInputFormat::NpmQuery => npm_query::parse(&source, rel),
        LicenseInputFormat::YarnTable => yarn_table::parse(&source),
        LicenseInputFormat::Cyclonedx => cyclonedx::parse(&source),
    };
    match parsed {
        Ok(entries) => Some(merge_entries(entries)),
        Err((line, detail)) => {
            diagnostics.unanalyzable(policy, unanalyzable_finding(rel, line, detail));
            None
        }
    }
}

fn generation_hint(format: LicenseInputFormat, rel: &str) -> String {
    match format {
        LicenseInputFormat::Pnpm => {
            format!("generate it with `pnpm licenses list --json > {rel}` before running check.")
        }
        LicenseInputFormat::NpmQuery => {
            format!("generate it with `npm query ':not(:root)' > {rel}` before running check.")
        }
        LicenseInputFormat::YarnTable => {
            format!("generate it with `yarn licenses list --json --no-progress > {rel}` before running check.")
        }
        LicenseInputFormat::Cyclonedx => {
            format!("generate a CycloneDX JSON report (e.g. `npm sbom --sbom-format cyclonedx > {rel}`) before running check.")
        }
    }
}

pub(super) fn parse_jsonc_body(
    source: &str,
    expected_msg: &str,
) -> Result<serde_json::Value, (usize, String)> {
    let body = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let parse_options = crate::config::jsonc_parse_options();
    match jsonc_parser::parse_to_serde_value(body, &parse_options) {
        Ok(Some(value)) => Ok(value),
        Ok(None) => Err((1, format!("{expected_msg} (empty input)"))),
        Err(error) => {
            let offset = error.range().start.min(body.len());
            let line = body[..offset].bytes().filter(|&b| b == b'\n').count() + 1;
            Err((line, format!("{expected_msg} ({error})")))
        }
    }
}

/// Absent or null means no version; any other non-string value is unanalyzable,
/// since dropping it would widen the entry to every version.
pub(super) fn optional_version(
    value: Option<&serde_json::Value>,
    describe: impl FnOnce() -> String,
) -> Result<Vec<String>, (usize, String)> {
    match value {
        None | Some(serde_json::Value::Null) => Ok(Vec::new()),
        Some(serde_json::Value::String(version)) => {
            let trimmed = version.trim();
            Ok(if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_owned()]
            })
        }
        Some(_) => Err((1, format!("{} has a non-string `version`.", describe()))),
    }
}

pub(super) fn combine_license_parts(
    mut parts: Vec<String>,
    joiner: &str,
    has_unrecognized: bool,
) -> Vec<String> {
    let mut results = Vec::new();
    if parts.len() == 1 {
        results.push(parts.remove(0));
    } else if parts.len() > 1 {
        results.push(parts.join(joiner));
    }
    if has_unrecognized || results.is_empty() {
        results.push(String::new());
    }
    results
}

fn merge_entries(entries: Vec<RawEntry>) -> Vec<PackageLicense> {
    let mut merged: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for entry in entries {
        let name = entry.name.trim().to_owned();
        let versions = merged.entry((name, entry.raw_license)).or_default();
        for version in entry.versions {
            let trimmed = version.trim();
            if !trimmed.is_empty() {
                versions.insert(trimmed.to_owned());
            }
        }
    }
    merged
        .into_iter()
        .map(|((name, raw_license), versions)| PackageLicense {
            name,
            versions: versions.into_iter().collect(),
            raw_license,
        })
        .collect()
}
