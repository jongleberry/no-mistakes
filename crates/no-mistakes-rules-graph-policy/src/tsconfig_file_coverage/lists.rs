use super::{finding, CompiledAuxiliary, CompiledOptions, RULE_ID};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const PROGRAM_KEYS: &[&str] = &["files", "include", "exclude", "references"];

pub(super) fn list_findings(
    root: &Path,
    opts: &CompiledOptions,
    tsconfigs: &BTreeSet<String>,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let mut findings = opts
        .invalid
        .iter()
        .map(|(option, index, path)| {
            entry_finding(
                opts,
                (option, *index),
                path,
                format!(
                    "tsconfig-file-coverage {option} entry `{path}` must be a repository-relative path without parent traversals"
                ),
            )
        })
        .collect::<Vec<_>>();
    for entry in &opts.allow {
        findings.extend(empty_reason(
            opts,
            ("allow", entry.index),
            &entry.path,
            &entry.reason,
        ));
    }
    let tracked_files = files
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect::<BTreeSet<_>>();
    for entry in &opts.auxiliary {
        findings.extend(auxiliary_findings(
            root,
            opts,
            entry,
            tsconfigs,
            &tracked_files,
            sources,
        ));
    }
    findings
}

fn entry_finding(
    opts: &CompiledOptions,
    entry: (&str, usize),
    path: &str,
    message: String,
) -> RuleFinding {
    opts.config
        .finding(RULE_ID, entry, message, path.to_string())
}

fn empty_reason(
    opts: &CompiledOptions,
    entry: (&str, usize),
    path: &str,
    reason: &str,
) -> Option<RuleFinding> {
    reason.trim().is_empty().then(|| {
        entry_finding(
            opts,
            entry,
            path,
            format!(
                "tsconfig-file-coverage {} entry `{path}` has an empty reason; write the reason or remove the entry",
                entry.0
            ),
        )
    })
}

fn auxiliary_findings(
    root: &Path,
    opts: &CompiledOptions,
    entry: &CompiledAuxiliary,
    tsconfigs: &BTreeSet<String>,
    tracked_files: &BTreeSet<String>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let item = ("auxiliaryConfigs", entry.index);
    let mut findings = Vec::from_iter(empty_reason(opts, item, &entry.path, &entry.reason));
    if !tsconfigs.contains(&entry.path) {
        findings.push(opts.config.stale(RULE_ID, item.0, item.1, &entry.path));
    }
    if !basename_matches(&entry.path, &entry.required_basename) {
        findings.push(entry_finding(
            opts,
            item,
            &entry.path,
            format!(
                "{}: auxiliary tsconfig basename must be {}",
                entry.path, entry.required_basename
            ),
        ));
    }
    if tsconfigs.contains(&entry.path) || tracked_files.contains(&entry.path) {
        findings.extend(program_key_findings(root, entry, sources));
    }
    findings
}

fn program_key_findings(
    root: &Path,
    entry: &CompiledAuxiliary,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let path = no_mistakes_core::config::resolve(root, Path::new(&entry.path));
    let Some(source) = no_mistakes_rule_kernel::source_access::read_language_source(sources, &path)
    else {
        return vec![finding(
            &entry.path,
            format!("{}: auxiliary tsconfig is not a JSON object", entry.path),
        )];
    };
    let parsed =
        jsonc_parser::parse_to_serde_value(&source, &jsonc_parser::ParseOptions::default())
            .ok()
            .flatten();
    let Some(object) = parsed.as_ref().and_then(serde_json::Value::as_object) else {
        return vec![finding(
            &entry.path,
            format!("{}: auxiliary tsconfig is not a JSON object", entry.path),
        )];
    };
    if !PROGRAM_KEYS.iter().any(|key| object.contains_key(*key)) {
        return Vec::new();
    }
    vec![finding(
        &entry.path,
        format!(
            "{}: auxiliary tsconfig must not declare files, include, exclude, or references",
            entry.path
        ),
    )]
}

fn basename_matches(path: &str, required: &str) -> bool {
    Path::new(path).file_name().and_then(|name| name.to_str()) == Some(required)
}
