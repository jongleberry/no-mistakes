pub(crate) use crate::resolve::resolve_gate_project_against_tracked;
pub use crate::resolve::resolve_gate_projects_against_tracked;
use crate::{command_scan, is_tsconfig_path, RULE_ID};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::{allow_usage::AllowUsage, finding::RuleFinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Reasoned exemptions keyed by the repository-relative tsconfig path.
    pub allow_projects: BTreeMap<String, String>,
}

/// Typecheck registrations a tsconfig can hold: CI workflow, local check command,
/// or a reasoned non-enforcing opt-out.
pub struct GateRegistrations<'a> {
    pub ci_projects: &'a BTreeSet<String>,
    pub local_projects: &'a BTreeSet<String>,
    pub non_enforcing: &'a BTreeSet<String>,
}

#[doc(hidden)]
pub fn scan_application(
    opts: &Options,
    tracked: &BTreeSet<String>,
    candidates: &BTreeSet<String>,
    registrations: GateRegistrations<'_>,
    config_file: &str,
    usage: &AllowUsage,
) -> Vec<RuleFinding> {
    let ci_projects = resolve_gate_projects_against_tracked(registrations.ci_projects, tracked);
    let local_projects =
        resolve_gate_projects_against_tracked(registrations.local_projects, tracked);
    let (allowlist, mut findings) = validate_allowlist(opts, tracked, config_file, usage);
    for project in candidates {
        let mut messages = Vec::new();
        if registrations.non_enforcing.contains(project) {
            messages.push(format!(
                "{project}: effective compilerOptions.noCheck is true, so tsc cannot enforce ordinary type errors; remove or disable noCheck, or add a reasoned allowProjects entry"
            ));
        } else {
            if !ci_projects.contains(project) {
                messages.push(format!(
                    "{project}: tsconfig has no CI typecheck registration; add a static `tsc --noEmit --project {project}` command to a configured workflow, or add a reasoned `allowProjects` entry"
                ));
            }
            if !local_projects.contains(project) {
                messages.push(format!(
                    "{project}: tsconfig has no local typecheck registration; add an `always: true` `checks.commands` entry with `fileArgs: none` that statically runs `tsc --noEmit --project {project}`, or add a reasoned `allowProjects` entry"
                ));
            }
        }
        if messages.is_empty() {
            continue;
        }
        if let Some(indices) = allowlist.get(project) {
            for index in indices {
                usage.mark(*index);
            }
            continue;
        }
        findings.extend(
            messages
                .into_iter()
                .map(|message| project_finding(project, message)),
        );
    }
    findings
}

fn validate_allowlist(
    opts: &Options,
    tracked: &BTreeSet<String>,
    config_file: &str,
    usage: &AllowUsage,
) -> (BTreeMap<String, Vec<usize>>, Vec<RuleFinding>) {
    let mut normalized = BTreeMap::<String, String>::new();
    let mut accepted = BTreeMap::new();
    let mut findings = Vec::new();
    for (index, (raw_path, reason)) in opts.allow_projects.iter().enumerate() {
        let Some(path) = command_scan::normalize_repo_relative(raw_path) else {
            findings.push(config_finding(
                config_file,
                raw_path,
                format!(
                    "allowProjects entry `{raw_path}` must be a static repository-relative tsconfig path"
                ),
            ));
            continue;
        };
        if !is_tsconfig_path(&path) {
            findings.push(config_finding(
                config_file,
                raw_path,
                format!("allowProjects entry `{raw_path}` is not a tsconfig path"),
            ));
            continue;
        }
        if reason.trim().is_empty() {
            findings.push(config_finding(
                config_file,
                raw_path,
                format!("allowProjects entry `{raw_path}` must include a non-empty reason"),
            ));
            continue;
        }
        if let Some(first) = normalized.insert(path.clone(), raw_path.clone()) {
            usage.inconclusive(index);
            findings.push(config_finding(
                config_file,
                raw_path,
                format!(
                    "allowProjects entries `{first}` and `{raw_path}` normalize to the same path `{path}`"
                ),
            ));
            continue;
        }
        if tracked.contains(&path) {
            accepted.entry(path).or_insert_with(Vec::new).push(index);
        }
    }
    (accepted, findings)
}

#[doc(hidden)]
pub fn project_finding(file: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message,
        import: None,
        target: None,
    }
}

fn config_finding(file: &str, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message,
        import: None,
        target: Some(target.to_string()),
    }
}

#[doc(hidden)]
pub fn local_typechecked_projects_from_commands<'a>(
    commands: impl IntoIterator<Item = &'a [String]>,
) -> BTreeSet<String> {
    commands
        .into_iter()
        .flat_map(|command| command_scan::scan_argv_for_typechecked_projects(command, "."))
        .collect()
}

#[doc(hidden)]
pub fn tracked_tsconfigs(root: &Path, paths: &[PathBuf]) -> BTreeSet<String> {
    paths
        .iter()
        .filter_map(|path| {
            command_scan::normalize_repo_relative(&relative_slash_path(root, path))
                .filter(|normalized| is_tsconfig_path(normalized))
        })
        .collect()
}
