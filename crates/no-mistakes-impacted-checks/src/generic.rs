use crate::glob::build_globset;
use crate::types::{CheckCommand, CheckKind, WarningRecord};
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::config::ci_checks::{CheckCommandDef, CheckFileArgs};
use std::collections::{BTreeMap, BTreeSet};

/// Evaluate configured `checks.commands` against changed files.
pub fn generic_checks(
    commands: &[CheckCommandDef],
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    mut matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
) -> Result<Vec<CheckCommand>> {
    let mut out = Vec::new();
    for def in commands {
        if skip_always && def.always {
            continue;
        }
        let include = build_globset(&def.include)?;
        let exclude = build_globset(&def.exclude)?;
        let entrypoints = build_globset(&def.entrypoints)?;
        let matched = if def.always {
            changed_files.to_vec()
        } else {
            let mut matched = Vec::new();
            for file in changed_files {
                if exclude.as_ref().is_some_and(|set| set.is_match(file)) {
                    continue;
                }
                let included = include.as_ref().is_some_and(|set| set.is_match(file));
                let via_entrypoint = if included {
                    false
                } else if let Some(set) = entrypoints.as_ref() {
                    matches_entrypoint(file, set)?
                } else {
                    false
                };
                if included || via_entrypoint {
                    matched.push(file.clone());
                }
            }
            matched
        };
        if matched.is_empty() && !def.always {
            continue;
        }
        let mut command = def.command.clone();
        let files = if def.file_args == CheckFileArgs::Append {
            // Append only surviving files — a per-file command (e.g. eslint) on a
            // deleted path would fail. Whole-project checks still trigger below.
            let appended: Vec<String> = matched
                .into_iter()
                .filter(|file| !missing.contains(file))
                .collect();
            if appended.is_empty() {
                continue;
            }
            command.extend(appended.iter().cloned());
            appended
        } else {
            matched
        };
        out.push(CheckCommand {
            name: def.name.clone(),
            kind: CheckKind::Generic,
            command,
            files,
        });
    }
    Ok(out)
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

/// Deduplicate commands by argv, preserving `Test` kind and merging sorted files.
pub fn dedupe_checks(checks: impl IntoIterator<Item = CheckCommand>) -> Vec<CheckCommand> {
    let mut by_command: BTreeMap<Vec<String>, CheckCommand> = BTreeMap::new();
    for mut check in checks {
        match by_command.get_mut(&check.command) {
            Some(existing) => {
                if check.kind == CheckKind::Test {
                    existing.kind = CheckKind::Test;
                }
                existing.files.append(&mut check.files);
            }
            None => {
                by_command.insert(check.command.clone(), check);
            }
        }
    }
    let mut unique: Vec<CheckCommand> = by_command.into_values().collect();
    for check in &mut unique {
        check.files.sort();
        check.files.dedup();
    }
    unique.sort_by(|a, b| a.command.cmp(&b.command));
    unique
}

/// Deduplicate warnings by `(type, file, message)` and sort deterministically.
pub fn dedupe_warnings<W: WarningRecord>(warnings: Vec<W>) -> Vec<W> {
    let mut seen = BTreeSet::new();
    let mut unique: Vec<W> = warnings
        .into_iter()
        .filter(|warning| {
            seen.insert((
                warning.warning_type().to_string(),
                warning.file().to_string(),
                warning.message().to_string(),
            ))
        })
        .collect();
    unique.sort_by(|a, b| (a.file(), a.message()).cmp(&(b.file(), b.message())));
    unique
}

#[cfg(test)]
mod tests;
