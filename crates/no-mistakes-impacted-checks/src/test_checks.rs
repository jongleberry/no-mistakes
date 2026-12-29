mod file_arg;

use crate::types::{CheckCommand, CheckKind, SelectedTestTarget};
pub use file_arg::{selector_boundary, split_runner_file_arg};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_GROUPED_COMMAND_CHARS: usize = 24_000;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct GroupedTestKey {
    cwd: Option<String>,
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

/// Group test targets by runner/config/project and append command invocations.
pub fn append_test_checks<'a>(
    checks: &mut Vec<CheckCommand>,
    targets: impl IntoIterator<Item = SelectedTestTarget<'a>>,
) {
    append_test_checks_with_budget(checks, targets, MAX_GROUPED_COMMAND_CHARS);
}

/// Group test targets into bounded command-line batches.
pub fn append_test_checks_with_budget<'a>(
    checks: &mut Vec<CheckCommand>,
    targets: impl IntoIterator<Item = SelectedTestTarget<'a>>,
    max_command_chars: usize,
) {
    let mut grouped: BTreeMap<GroupedTestKey, GroupedEntries> = BTreeMap::new();
    for item in targets {
        let target = item.target;
        // Mapped Vitest selectors are relative to cwd, including ../ paths.
        // Keep the original repository path for attribution in CheckCommand.files.
        let selector = item
            .cwd
            .and_then(|_| target.runner_args.last())
            .map_or(item.test_file, String::as_str);
        let (runner_args, file_arg) =
            split_runner_file_arg(target.runner, target.runner_args, selector);
        if file_arg.is_some() && !supports_multi_file_args(target.runner) {
            let mut command = target.base_command.to_vec();
            command.extend(target.runner_args.iter().cloned());
            checks.push(CheckCommand {
                cwd: item.cwd.map(str::to_string),
                name: target.runner.to_string(),
                kind: CheckKind::Test,
                command,
                files: vec![item.test_file.to_string()],
            });
            continue;
        }
        let key = GroupedTestKey {
            cwd: item.cwd.map(str::to_string),
            runner: target.runner.to_string(),
            config: target.config.map(str::to_string),
            project: target.project.map(str::to_string),
            base_command: target.base_command.to_vec(),
            runner_args,
            appends_file_args: file_arg.is_some(),
        };
        let entry = grouped.entry(key).or_default();
        if let Some(arg) = file_arg {
            entry
                .selector_files
                .entry(arg)
                .or_default()
                .insert(item.test_file.to_string());
        } else {
            entry.files.insert(item.test_file.to_string());
        }
    }
    for (key, entries) in grouped {
        emit_grouped_checks(checks, key, entries, max_command_chars);
    }
}

fn supports_multi_file_args(runner: &str) -> bool {
    !matches!(runner, "php" | "python")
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
            cwd: key.cwd,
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
    let mut batch_args = Vec::new();
    let mut batch_files = BTreeSet::new();
    let mut batch_len = fixed_len;

    for (selector, matched_files) in entries.selector_files {
        let selector_len = selector.len() + 3;
        if !batch_args.is_empty() && batch_len + selector_len > max_command_chars {
            flush_batch(checks, &key, &mut batch_args, &mut batch_files);
            batch_len = fixed_len;
        }
        batch_args.push(selector);
        batch_files.extend(matched_files);
        batch_len += selector_len;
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
    let split = file_arg::selector_boundary(&key.runner, &key.runner_args);
    let (before, after) = key.runner_args.split_at(split);
    command.extend_from_slice(before);
    command.append(batch_args);
    command.extend_from_slice(after);
    checks.push(CheckCommand {
        cwd: key.cwd.clone(),
        name: key.runner.clone(),
        kind: CheckKind::Test,
        command,
        files: std::mem::take(batch_files).into_iter().collect(),
    });
}

#[cfg(test)]
mod tests;
