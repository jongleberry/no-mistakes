use crate::prepared::PreparedGenericChecks;
use crate::types::{CheckCommand, CheckKind, WarningRecord};
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::config::ci_checks::CheckCommandDef;
use std::collections::{BTreeMap, BTreeSet};

/// Evaluate configured `checks.commands` against changed files.
pub fn generic_checks(
    commands: &[CheckCommandDef],
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
) -> Result<Vec<CheckCommand>> {
    PreparedGenericChecks::new(commands)?.match_files(
        changed_files,
        missing,
        skip_always,
        matches_entrypoint,
    )
}

/// Evaluate configured `checks.commands` against changed files, including opt-in task inputs.
pub fn generic_checks_with_task_inputs(
    commands: &[CheckCommandDef],
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
    matches_task_input: impl FnMut(usize, &str) -> Result<bool>,
) -> Result<Vec<CheckCommand>> {
    PreparedGenericChecks::new(commands)?.match_files_with_task_inputs(
        changed_files,
        missing,
        skip_always,
        matches_entrypoint,
        matches_task_input,
    )
}

/// Apply `supersedes` overrides among generic checks and merge with test checks.
pub fn merge_generic_checks(
    commands: &[CheckCommandDef],
    test_checks: Vec<CheckCommand>,
    mut generic: Vec<CheckCommand>,
) -> Vec<CheckCommand> {
    if commands.iter().all(|def| def.supersedes.is_empty()) {
        return dedupe_checks(test_checks.into_iter().chain(generic));
    }
    let positions: BTreeMap<_, _> = generic
        .iter()
        .enumerate()
        .map(|(index, check)| (check.name.clone(), index))
        .collect();
    let mut covered = BTreeSet::new();
    let mut superseding = BTreeSet::new();
    for def in commands {
        let Some(&replacement) = positions.get(&def.name) else {
            continue;
        };
        for &target in def.supersedes.iter().filter_map(|name| positions.get(name)) {
            let files = std::mem::take(&mut generic[target].files);
            generic[replacement].files.extend(files);
            covered.insert(target);
            superseding.insert(replacement);
        }
    }
    let mut preferred = Vec::new();
    let mut ordinary = Vec::new();
    for (index, check) in generic.into_iter().enumerate() {
        if superseding.contains(&index) {
            preferred.push(check);
        } else if !covered.contains(&index) {
            ordinary.push(check);
        }
    }
    dedupe_checks(preferred.into_iter().chain(test_checks).chain(ordinary))
}

/// Deduplicate commands by argv and directory, preserving `Test` kind and merging sorted files.
pub fn dedupe_checks(checks: impl IntoIterator<Item = CheckCommand>) -> Vec<CheckCommand> {
    let mut by_command = BTreeMap::<_, CheckCommand>::new();
    for mut check in checks {
        let directory = check.cwd.as_deref().filter(|cwd| *cwd != ".");
        let key = (check.command.clone(), directory.map(str::to_owned));
        match by_command.get_mut(&key) {
            Some(existing) => {
                if check.kind == CheckKind::Test {
                    existing.kind = CheckKind::Test;
                    existing.cwd = check.cwd;
                }
                existing.files.append(&mut check.files);
            }
            None => {
                by_command.insert(key, check);
            }
        }
    }
    let mut unique: Vec<CheckCommand> = by_command.into_values().collect();
    for check in &mut unique {
        check.files.sort();
        check.files.dedup();
    }
    unique
}

/// Deduplicate warnings by `(type, file, message, line)` and sort deterministically.
pub fn dedupe_warnings<W: WarningRecord>(warnings: Vec<W>) -> Vec<W> {
    let mut seen = BTreeSet::new();
    let mut unique: Vec<W> = warnings
        .into_iter()
        .filter(|warning| {
            seen.insert((
                warning.warning_type().to_string(),
                warning.file().to_string(),
                warning.message().to_string(),
                warning.line(),
            ))
        })
        .collect();
    unique
        .sort_by(|a, b| (a.file(), a.message(), a.line()).cmp(&(b.file(), b.message(), b.line())));
    unique
}

#[cfg(test)]
mod tests;
