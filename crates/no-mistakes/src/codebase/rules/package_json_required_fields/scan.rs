use super::{pkg_rel, Options};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use no_mistakes_rules_quality::package_json_required_fields::{check_package, finding};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &Options,
    manifests: &[PathBuf],
    all_files: &[PathBuf],
    sources: &SourceStore,
    audit: Option<&super::ExceptionAudit>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    if !opts.has_requirements() {
        return findings;
    }
    for path in manifests {
        if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
            continue;
        }
        let rel = pkg_rel(root, path);
        let json = match sources.parse_json_path(path) {
            Ok(json) => json,
            Err(error) => {
                findings.push(finding(
                    &rel,
                    format!("{rel}: cannot verify required package fields because the manifest could not be read or parsed: {error}. Repair the JSON or restore read access."),
                    "unanalyzable",
                ));
                continue;
            }
        };
        if let Some(audit) = audit {
            audit.checked(path);
        }
        let usage = audit.map(|a| &a.audit.usage);
        for mut finding in check_package(&rel, path, all_files, opts, &json, usage) {
            // A missing field has no line of its own.
            finding.line = finding
                .target
                .as_deref()
                .and_then(|field| sources.key_line(path, &ConfigPath::default().key(field)))
                .unwrap_or(1);
            findings.push(finding);
        }
    }
    findings
}
