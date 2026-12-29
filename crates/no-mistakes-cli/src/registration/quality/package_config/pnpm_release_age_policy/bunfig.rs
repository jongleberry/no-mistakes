use super::inputs::{active_names, bun_lockfile_keys, Origins};
use super::policy::ExcludeEntry;
use super::scan::{finding, finish_scan, ScanInputs};
use super::{rel, ClassifiedFinding, Options, RULE_ID};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn scan_bunfig(
    root: &Path,
    opts: &Options,
    bunfig_rel: &str,
    files: &[PathBuf],
    inputs: (&HashMap<String, &PathBuf>, &SourceStore, &ConfigEntries),
) -> Vec<ClassifiedFinding> {
    let (by_rel, sources, _) = inputs;
    let Some(bunfig_path) = by_rel.get(bunfig_rel) else {
        return Vec::new();
    };
    let source = match sources.read_path(bunfig_path) {
        Ok(source) => source,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root,
                    bunfig_path,
                    RULE_ID,
                    error,
                ),
            ];
        }
    };
    let doc = match toml::from_str::<toml::Value>(&source) {
        Ok(value) => value,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root,
                    bunfig_path,
                    RULE_ID,
                    format!("failed to parse TOML: {error}"),
                ),
            ];
        }
    };

    let mut findings = Vec::new();
    let file = rel(root, bunfig_path);
    let install = doc.get("install").and_then(toml::Value::as_table);

    let age = install.and_then(|table| table.get("minimumReleaseAge"));
    if !is_valid_minimum_release_age(age) {
        findings.push(ClassifiedFinding::Definite(finding(
            file.clone(),
            format!(
                "{file}: \"minimumReleaseAge\" must be a positive integer (seconds) or Bun duration string (e.g. \"3d\", \"72h\", \"30m\", \"60s\", \"1w\")"
            ),
            "minimumReleaseAge",
        )));
    }

    let exclude = extract_excludes(install, &file, &mut findings);

    let mut origins = Origins::default();
    let lockfile_keys = match by_rel.get(opts.lockfile_path()) {
        Some(path) => match bun_lockfile_keys(sources, path, &mut origins) {
            Ok(keys) => Some(keys),
            Err(message) => {
                findings.push(
                    no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                        root, path, RULE_ID, message,
                    ),
                );
                None
            }
        },
        None => None,
    };

    let lockfile = no_mistakes_invocation::RepoPath::resolve_os_path(root, opts.lockfile_path());
    let mut manifest_findings = Vec::new();
    let manifest_names = active_names(
        root,
        files,
        sources,
        &mut manifest_findings,
        &mut origins,
        &super::catalogs::bun(root, &lockfile, sources),
    );
    let complete_names = manifest_findings.is_empty()
        && !findings
            .iter()
            .any(|item| matches!(item, ClassifiedFinding::Unanalyzable(_)));
    findings.extend(manifest_findings);

    finish_scan(
        root,
        opts,
        inputs,
        ScanInputs {
            exclude,
            manifest_names,
            lockfile_keys,
            never_downloaded: origins.never_downloaded(),
            complete_names,
            findings,
        },
    )
}

fn extract_excludes(
    install: Option<&toml::map::Map<String, toml::Value>>,
    file: &str,
    findings: &mut Vec<ClassifiedFinding>,
) -> Vec<ExcludeEntry> {
    let Some(value) = install.and_then(|table| table.get("minimumReleaseAgeExcludes")) else {
        return Vec::new();
    };
    let Some(array) = value.as_array() else {
        findings.push(ClassifiedFinding::Definite(finding(
            file.to_string(),
            format!("{file}: \"minimumReleaseAgeExcludes\" must be an array of strings"),
            "minimumReleaseAgeExcludes",
        )));
        return Vec::new();
    };
    let mut entries = Vec::with_capacity(array.len());
    let mut reported_non_string = false;
    for item in array {
        match item.as_str() {
            Some(name) => entries.push(ExcludeEntry::Name(name.to_string())),
            None => {
                if !reported_non_string {
                    findings.push(ClassifiedFinding::Definite(finding(
                        file.to_string(),
                        format!("{file}: \"minimumReleaseAgeExcludes\" entries must be strings"),
                        "minimumReleaseAgeExcludes",
                    )));
                    reported_non_string = true;
                }
                entries.push(ExcludeEntry::Other);
            }
        }
    }
    entries
}

pub(crate) fn is_valid_minimum_release_age(value: Option<&toml::Value>) -> bool {
    match value {
        Some(toml::Value::Integer(seconds)) => *seconds > 0,
        Some(toml::Value::String(raw)) => is_valid_bun_duration(raw),
        _ => false,
    }
}

pub(crate) fn is_valid_bun_duration(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    let unit = bytes[bytes.len() - 1];
    if !matches!(unit, b's' | b'm' | b'h' | b'd' | b'w') {
        return false;
    }
    let digits = &raw[..raw.len() - 1];
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && digits.parse::<u64>().is_ok_and(|value| value > 0)
}
