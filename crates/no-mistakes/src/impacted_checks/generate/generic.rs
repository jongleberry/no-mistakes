use super::super::{CheckCommand, CheckKind};
use super::entrypoints::EntrypointReachability;
use crate::config::v2::schema::{CheckFileArgs, NoMistakesConfig};
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::Warning;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::tests::impacted_checks) fn generic_checks(
    config: &NoMistakesConfig,
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    request: Option<&PreparedTestPlanRequest>,
) -> Result<Vec<CheckCommand>> {
    let mut reachability = EntrypointReachability::new(request, missing);
    let mut out = Vec::new();
    for def in &config.checks.commands {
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
                    reachability.matches_entrypoint(file, set)?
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

pub(in crate::tests::impacted_checks) fn merge_generic_checks(
    config: &NoMistakesConfig,
    test_checks: Vec<CheckCommand>,
    mut generic: Vec<CheckCommand>,
) -> Vec<CheckCommand> {
    if config
        .checks
        .commands
        .iter()
        .all(|def| def.supersedes.is_empty())
    {
        return dedupe_checks(test_checks.into_iter().chain(generic));
    }
    let positions: BTreeMap<_, _> = generic
        .iter()
        .enumerate()
        .map(|(index, check)| (check.name.clone(), index))
        .collect();
    let mut covered = BTreeSet::new();
    let mut superseding = BTreeSet::new();
    for def in &config.checks.commands {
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

pub(super) fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = crate::codebase::glob_normalize::normalize(pattern);
        builder.add(Glob::new(&pattern)?);
    }
    Ok(Some(builder.build()?))
}

pub(in crate::tests::impacted_checks) fn dedupe_checks(
    checks: impl IntoIterator<Item = CheckCommand>,
) -> Vec<CheckCommand> {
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

pub(in crate::tests::impacted_checks) fn dedupe_warnings(warnings: Vec<Warning>) -> Vec<Warning> {
    let mut seen = BTreeSet::new();
    let mut unique: Vec<Warning> = warnings
        .into_iter()
        .filter(|warning| {
            seen.insert((
                warning.r#type.clone(),
                warning.file.clone(),
                warning.message.clone(),
            ))
        })
        .collect();
    unique.sort_by(|a, b| (&a.file, &a.message).cmp(&(&b.file, &b.message)));
    unique
}
