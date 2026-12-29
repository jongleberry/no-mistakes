use super::inputs::{active_names, cooldown, lockfile_keys, Origins};
use super::policy::{check_with_complete_names, ExcludeEntry, FileKind, Issue, Snapshot};
use super::{rel, ClassifiedFinding, Options, RULE_ID};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value as Yaml;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    entries: &ConfigEntries,
) -> Vec<ClassifiedFinding> {
    let by_rel: HashMap<String, &PathBuf> =
        files.iter().map(|path| (rel(root, path), path)).collect();
    if let Some(bunfig_rel) = opts.bunfig_path() {
        let inputs = (&by_rel, sources, entries);
        return super::bunfig::scan_bunfig(root, opts, bunfig_rel, files, inputs);
    }
    let Some(workspace) = by_rel.get(opts.workspace_yaml()) else {
        return Vec::new();
    };
    let source = match sources.read_path(workspace) {
        Ok(source) => source,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root, workspace, RULE_ID, error,
                ),
            ]
        }
    };
    let yaml = match serde_yaml::from_str::<Yaml>(&source) {
        Ok(Yaml::Mapping(map)) => Yaml::Mapping(map),
        Ok(_) => return Vec::new(),
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root,
                    workspace,
                    RULE_ID,
                    format!("failed to parse YAML: {error}"),
                ),
            ];
        }
    };
    let mut findings = Vec::new();
    let mut origins = Origins::default();
    let lockfile_keys = match by_rel.get(opts.lockfile_path()) {
        Some(path) => match lockfile_keys(sources, path, &mut origins) {
            Ok(keys) => keys,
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
    let catalogs = super::catalogs::pnpm(workspace, &source, sources);
    let manifest_names = active_names(root, files, sources, &mut findings, &mut origins, &catalogs);
    let complete_names = findings.is_empty();
    let (exclude, included_findings) = super::included_exclude::included_exclude(
        root,
        workspace,
        &source,
        sources,
        exclude_entries(&yaml),
    );
    findings.extend(included_findings);
    finish_scan(
        root,
        opts,
        (&by_rel, sources, entries),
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

pub(super) struct ScanInputs {
    pub(super) exclude: Vec<ExcludeEntry>,
    pub(super) manifest_names: HashSet<String>,
    pub(super) lockfile_keys: Option<Vec<String>>,
    pub(super) never_downloaded: HashSet<String>,
    pub(super) complete_names: bool,
    pub(super) findings: Vec<ClassifiedFinding>,
}

pub(super) fn finish_scan(
    root: &Path,
    opts: &Options,
    (by_rel, sources, entries): (&HashMap<String, &PathBuf>, &SourceStore, &ConfigEntries),
    inputs: ScanInputs,
) -> Vec<ClassifiedFinding> {
    let ScanInputs {
        exclude,
        manifest_names,
        lockfile_keys,
        never_downloaded,
        complete_names,
        mut findings,
    } = inputs;
    let dependabot_path = super::dependabot_path::dependabot_scan_path(opts, by_rel);
    let cooldown = match by_rel.get(&dependabot_path) {
        Some(path) => match cooldown(sources, path) {
            Ok(value) => value,
            Err(error) => {
                findings.push(
                    no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                        root, path, RULE_ID, error,
                    ),
                );
                None
            }
        },
        None => None,
    };
    let snapshot = Snapshot {
        exclude,
        cooldown,
        manifest_names,
        lockfile_keys,
        never_downloaded,
    };
    findings.extend(
        check_with_complete_names(opts, &snapshot, complete_names)
            .into_iter()
            .map(|issue| {
                let inputs = (by_rel, dependabot_path.as_str(), entries);
                ClassifiedFinding::Definite(issue_finding(root, opts, inputs, issue))
            }),
    );
    findings
}

fn exclude_entries(yaml: &Yaml) -> Vec<ExcludeEntry> {
    match yaml.get("minimumReleaseAgeExclude") {
        Some(Yaml::Sequence(seq)) => seq
            .iter()
            .map(|entry| match entry.as_str() {
                Some(name) => ExcludeEntry::Name(name.to_string()),
                None => ExcludeEntry::Other,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn issue_finding(
    root: &Path,
    opts: &Options,
    (by_rel, dependabot_path, entries): (&HashMap<String, &PathBuf>, &str, &ConfigEntries),
    issue: Issue,
) -> RuleFinding {
    let rel_path = match issue.file {
        FileKind::Workspace => opts.source_path().to_string(),
        FileKind::Dependabot => dependabot_path.to_string(),
        FileKind::Lockfile => opts.lockfile_path().to_string(),
        FileKind::Config(option, entry) => {
            let mut finding =
                entries.finding(RULE_ID, (option, entry), issue.message, issue.target);
            finding.message = format!("{}: {}", finding.file, finding.message);
            return finding;
        }
    };
    let file = by_rel
        .get(&rel_path)
        .map(|path| rel(root, path))
        .unwrap_or(rel_path);
    finding(
        file.clone(),
        format!("{file}: {}", issue.message),
        &issue.target,
    )
}

pub(super) fn finding(file: String, message: String, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file,
        line: 1,
        message,
        import: None,
        target: Some(target.to_string()),
    }
}
