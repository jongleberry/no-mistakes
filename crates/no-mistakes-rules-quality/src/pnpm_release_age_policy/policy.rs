use super::lockfile::{lock_key_matches_selector, package_name_from_lock_key};
use super::Options;
use std::collections::HashSet;

mod checks;
mod package_glob;
mod registry;
pub(super) mod validation;

pub struct Issue {
    pub file: FileKind,
    pub message: String,
    pub target: String,
}

#[derive(Clone, Copy)]
pub enum FileKind {
    Workspace,
    Dependabot,
    Lockfile,
}

pub struct Snapshot {
    pub exclude: Vec<ExcludeEntry>,
    pub cooldowns: Vec<NpmCooldown>,
    pub manifest_names: HashSet<String>,
    pub lockfile_keys: Option<Vec<String>>,
}

pub enum ExcludeEntry {
    Name(String),
    Other,
    Conflict,
}

/// `cooldown.exclude` of one Dependabot npm entry that covers the root.
pub struct NpmCooldown {
    /// Position in `updates`.
    pub update: usize,
    pub exclude: Vec<CooldownEntry>,
}

pub enum CooldownEntry {
    Pattern(String),
    Other,
}

pub fn check_with_complete_names(
    opts: &Options,
    snapshot: &Snapshot,
    complete: bool,
) -> Vec<Issue> {
    let mut issues = Vec::new();
    let lock_names: HashSet<&str> = snapshot
        .lockfile_keys
        .iter()
        .flatten()
        .filter_map(|key| package_name_from_lock_key(key))
        .collect();
    let active_names = snapshot
        .manifest_names
        .iter()
        .map(String::as_str)
        .chain(lock_names.iter().copied())
        .collect();
    let registry = registry::Registry::new(opts, &active_names, lock_names, complete, &mut issues);
    checks::exclude(
        &mut issues,
        &snapshot.exclude,
        &registry,
        opts.exclude_key(),
    );
    for cooldown in &snapshot.cooldowns {
        let first = issues.len();
        checks::dependabot(&mut issues, &cooldown.exclude, &registry);
        if snapshot.cooldowns.len() > 1 {
            for issue in &mut issues[first..] {
                issue.message += &format!(" (updates[{}])", cooldown.update);
            }
        }
    }
    checks::graph(
        &mut issues,
        opts,
        &active_names,
        &registry.permanent,
        complete,
    );
    if let Some(keys) = &snapshot.lockfile_keys {
        checks::temporary_lockfile(
            &mut issues,
            keys,
            &registry.temporary,
            lock_key_matches_selector,
        );
    }
    issues
}

fn push(issues: &mut Vec<Issue>, file: FileKind, target: &str, detail: &str) {
    issues.push(Issue {
        file,
        message: format!("\"{target}\" {detail}"),
        target: target.to_string(),
    });
}
