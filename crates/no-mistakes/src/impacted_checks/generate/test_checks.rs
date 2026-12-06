use super::super::{CheckCommand, CheckKind};
use crate::tests::TestPlan;
use std::collections::{BTreeMap, BTreeSet};

const MAX_GROUPED_COMMAND_CHARS: usize = 24_000;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct GroupedTestKey {
    runner: String,
    config: Option<String>,
    project: Option<String>,
    base_command: Vec<String>,
    runner_args: Vec<String>,
    appends_file_args: bool,
}

#[derive(Default)]
struct GroupedEntries {
    selector_files: BTreeMap<String, BTreeSet<String>>,
    files: BTreeSet<String>,
}

pub(super) fn append_test_checks(checks: &mut Vec<CheckCommand>, plan: &TestPlan) {
    append_test_checks_with_budget(checks, plan, MAX_GROUPED_COMMAND_CHARS);
}

pub(super) fn append_test_checks_with_budget(
    checks: &mut Vec<CheckCommand>,
    plan: &TestPlan,
    max_command_chars: usize,
) {
    let mut grouped: BTreeMap<GroupedTestKey, GroupedEntries> = BTreeMap::new();
    for test in &plan.selected_tests {
        for target in &test.targets {
            let (runner_args, file_arg) =
                crate::tests::plan_finish::split_runner_file_arg(target, &test.test_file);
            if file_arg.is_some() && !supports_multi_file_args(&target.runner) {
                let mut command = target.base_command.clone();
                command.extend(target.runner_args.iter().cloned());
                checks.push(CheckCommand {
                    name: target.runner.clone(),
                    kind: CheckKind::Test,
                    command,
                    files: vec![test.test_file.clone()],
                });
                continue;
            }
            let key = GroupedTestKey {
                runner: target.runner.clone(),
                config: target.config.clone(),
                project: target.project.clone(),
                base_command: target.base_command.clone(),
                runner_args,
                appends_file_args: file_arg.is_some(),
            };
            let entry = grouped.entry(key).or_default();
            if let Some(arg) = file_arg {
                entry
                    .selector_files
                    .entry(arg)
                    .or_default()
                    .insert(test.test_file.clone());
            } else {
                entry.files.insert(test.test_file.clone());
            }
        }
    }
    for (key, entries) in grouped {
        emit_grouped_checks(checks, key, entries, max_command_chars);
    }
}

fn supports_multi_file_args(runner: &str) -> bool {
    runner != "php"
}

fn emit_grouped_checks(
    checks: &mut Vec<CheckCommand>,
    key: GroupedTestKey,
    entries: GroupedEntries,
    max_command_chars: usize,
) {
    if !key.appends_file_args {
        let mut command = key.base_command;
        command.extend(key.runner_args);
        checks.push(CheckCommand {
            name: key.runner,
            kind: CheckKind::Test,
            command,
            files: entries.files.into_iter().collect(),
        });
        return;
    }

    let fixed_len: usize = key
        .base_command
        .iter()
        .chain(&key.runner_args)
        .map(|arg| arg.len() + 3)
        .sum();
    let avoid_same_basename = key.base_command.first().map(String::as_str) == Some("pytest");
    let mut batch_args = Vec::new();
    let mut batch_files = BTreeSet::new();
    let mut batch_basenames = BTreeSet::new();
    let mut batch_len = fixed_len;

    for (selector, matched_files) in entries.selector_files {
        let selector_len = selector.len() + 3;
        let basename = selector.rsplit('/').next().unwrap_or(selector.as_str());
        if !batch_args.is_empty()
            && (batch_len + selector_len > max_command_chars
                || (avoid_same_basename && batch_basenames.contains(basename)))
        {
            flush_batch(checks, &key, &mut batch_args, &mut batch_files);
            batch_basenames.clear();
            batch_len = fixed_len;
        }
        batch_args.push(selector.clone());
        batch_files.extend(matched_files);
        batch_len += selector_len;
        if avoid_same_basename {
            batch_basenames.insert(selector.rsplit('/').next().unwrap_or(&selector).to_string());
        }
    }
    if !batch_args.is_empty() {
        flush_batch(checks, &key, &mut batch_args, &mut batch_files);
    }
}

fn flush_batch(
    checks: &mut Vec<CheckCommand>,
    key: &GroupedTestKey,
    batch_args: &mut Vec<String>,
    batch_files: &mut BTreeSet<String>,
) {
    let mut command = key.base_command.clone();
    command.extend(key.runner_args.iter().cloned());
    command.append(batch_args);
    checks.push(CheckCommand {
        name: key.runner.clone(),
        kind: CheckKind::Test,
        command,
        files: std::mem::take(batch_files).into_iter().collect(),
    });
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "test_checks_tests.rs"]
mod tests;
