use super::lockfile::{lock_key_matches_selector, package_name_from_lock_key};
use super::Options;
use no_mistakes_rule_kernel::config_entries::Entry;
use std::collections::HashSet;

mod checks;
mod dependabot;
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
    /// One entry of an option in the no-mistakes config.
    Config(&'static str, Entry<'static>),
}

#[derive(Default)]
pub struct Snapshot {
    pub exclude: Vec<ExcludeEntry>,
    pub cooldown: Option<Vec<CooldownPolicy>>,
    pub manifest_names: HashSet<String>,
    pub lockfile_keys: Option<Vec<String>>,
    /// Active names that only ever resolve to a local folder or file.
    pub never_downloaded: HashSet<String>,
}

pub struct CooldownPolicy {
    pub entries: Vec<CooldownEntry>,
    pub include: Vec<CooldownEntry>,
    pub update_index: usize,
}

pub enum ExcludeEntry {
    Name(String),
    Other,
    Conflict,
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
    if let Some(cooldowns) = &snapshot.cooldown {
        let multiple = cooldowns.len() > 1;
        for cooldown in cooldowns {
            dependabot::dependabot(
                &mut issues,
                cooldown,
                &registry,
                multiple.then_some(cooldown.update_index),
            );
        }
    }
    checks::graph(
        &mut issues,
        opts,
        &active_names,
        &registry.permanent,
        &snapshot.never_downloaded,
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
