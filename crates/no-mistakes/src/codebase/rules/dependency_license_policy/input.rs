use super::findings::unanalyzable_finding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PackageLicense {
    pub(super) name: String,
    pub(super) versions: Vec<String>,
    pub(super) raw_license: String,
}

#[derive(Deserialize)]
struct RawPackage {
    name: String,
    #[serde(default)]
    versions: Vec<String>,
    #[serde(default)]
    license: Option<String>,
}

pub(super) fn load_packages(
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) -> Option<Vec<PackageLicense>> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    1,
                    format!(
                        "could not read license report ({error}); generate it with `pnpm licenses list --json > {rel}` before running check."
                    ),
                ),
            );
            return None;
        }
    };

    let body = source.strip_prefix('\u{FEFF}').unwrap_or(&source);
    let parse_options = crate::config::jsonc_parse_options();
    let parsed_value = match jsonc_parser::parse_to_serde_value(body, &parse_options) {
        Ok(Some(value)) => value,
        Ok(None) => {
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    1,
                    "could not parse pnpm licenses JSON (empty input); expected the object output of `pnpm licenses list --json`.".to_owned(),
                ),
            );
            return None;
        }
        Err(error) => {
            let offset = error.range().start.min(body.len());
            let line = body[..offset].bytes().filter(|&b| b == b'\n').count() + 1;
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    line,
                    format!(
                        "could not parse pnpm licenses JSON ({error}); expected the object output of `pnpm licenses list --json`."
                    ),
                ),
            );
            return None;
        }
    };

    let grouped: BTreeMap<String, Vec<RawPackage>> = match serde_json::from_value(parsed_value) {
        Ok(grouped) => grouped,
        Err(error) => {
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    1,
                    format!(
                        "could not parse pnpm licenses JSON ({error}); expected the object output of `pnpm licenses list --json`."
                    ),
                ),
            );
            return None;
        }
    };

    let mut merged: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (group_license, entries) in grouped {
        for entry in entries {
            let name = entry.name.trim().to_owned();
            let raw_license = entry.license.unwrap_or_else(|| group_license.clone());
            let versions = merged.entry((name, raw_license)).or_default();
            for version in entry.versions {
                let trimmed = version.trim();
                if !trimmed.is_empty() {
                    versions.insert(trimmed.to_owned());
                }
            }
        }
    }

    let packages = merged
        .into_iter()
        .map(|((name, raw_license), versions)| PackageLicense {
            name,
            versions: versions.into_iter().collect(),
            raw_license,
        })
        .collect();
    Some(packages)
}
