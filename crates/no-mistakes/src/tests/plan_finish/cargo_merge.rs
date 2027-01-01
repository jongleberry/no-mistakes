#[path = "cargo_package.rs"]
mod cargo_package;
use super::GroupedExecutionTarget;
use crate::tests::targets_commands::fits_cargo_command;
use std::collections::{BTreeMap, BTreeSet};

type CargoMergeKey = (
    Option<String>,
    Option<String>,
    Option<String>,
    Vec<String>,
    Vec<String>,
);

enum CargoFilter {
    Unfiltered,
    Modules(Vec<String>),
    Raw,
}

pub(super) fn merge_cargo_execution_targets(
    mut groups: Vec<GroupedExecutionTarget>,
) -> Vec<GroupedExecutionTarget> {
    let mut out = Vec::new();
    let mut merged: BTreeMap<CargoMergeKey, (Vec<GroupedExecutionTarget>, BTreeSet<String>)> =
        BTreeMap::new();

    cargo_package::absorb_named_targets(&mut groups);
    for group in groups {
        if group.runner != "cargo" {
            out.push(group);
            continue;
        }
        let (base_args, _) = split_cargo_filter(&group.base_command, &group.runner_args);
        let key = (
            group.config.clone(),
            group.project.clone(),
            group.name.clone(),
            group.base_command.clone(),
            base_args,
        );
        let entry = merged
            .entry(key)
            .or_insert_with(|| (Vec::new(), BTreeSet::new()));
        entry.1.extend(group.test_files.iter().cloned());
        entry.0.push(group);
    }

    for ((config, project, name, base_command, base_args), (bucket, test_files)) in merged {
        let combined_args = combine_cargo_bucket(&base_command, &base_args, &bucket);
        if let Some(runner_args) = combined_args {
            out.push(GroupedExecutionTarget {
                cwd: None,
                runner: "cargo".into(),
                config,
                project,
                name,
                base_command,
                runner_args,
                test_files: test_files.into_iter().collect(),
            });
        } else {
            out.extend(bucket);
        }
    }
    out
}

fn combine_cargo_bucket(
    base_command: &[String],
    base_args: &[String],
    bucket: &[GroupedExecutionTarget],
) -> Option<Vec<String>> {
    let nextest = is_nextest(base_command);
    let mut mod_paths = BTreeSet::new();
    for group in bucket {
        let (_, filter) = split_cargo_filter(base_command, &group.runner_args);
        match filter {
            CargoFilter::Unfiltered => return Some(base_args.to_vec()),
            CargoFilter::Modules(paths) => mod_paths.extend(paths),
            CargoFilter::Raw if bucket.len() == 1 => return Some(group.runner_args.clone()),
            CargoFilter::Raw => return None,
        }
    }
    let collapsed = collapse_module_prefixes(mod_paths.into_iter().collect());
    let mut runner_args = base_args.to_vec();
    if collapsed.is_empty() {
        return Some(runner_args);
    }
    if nextest {
        runner_args.push("-E".into());
        let expr = if collapsed.len() == 1 {
            format!("test(/^{}::/)", collapsed[0])
        } else {
            format!("test(/^(?:{})::/)", collapsed.join("|"))
        };
        runner_args.push(expr);
    } else {
        runner_args.push("--".into());
        runner_args.extend(collapsed.into_iter().map(|path| format!("{path}::")));
    }
    if !fits_cargo_command(base_command, &runner_args) {
        // Run the whole target so every selected module still runs.
        runner_args.truncate(base_args.len());
    }
    Some(runner_args)
}

fn is_nextest(base_command: &[String]) -> bool {
    base_command.iter().any(|arg| arg == "nextest")
}

fn split_cargo_filter(
    base_command: &[String],
    runner_args: &[String],
) -> (Vec<String>, CargoFilter) {
    if is_nextest(base_command) {
        if let Some(pos) = runner_args.windows(2).position(|w| w[0] == "-E") {
            let expr = &runner_args[pos + 1];
            let base = runner_args[..pos].to_vec();
            if let Some(paths) = parse_nextest_mod_expr(expr) {
                return (base, CargoFilter::Modules(paths));
            }
            return (base, CargoFilter::Raw);
        }
        return (runner_args.to_vec(), CargoFilter::Unfiltered);
    }
    if let Some(pos) = runner_args.iter().position(|arg| arg == "--") {
        let base = runner_args[..pos].to_vec();
        let rest = &runner_args[pos + 1..];
        let mut paths = Vec::new();
        for arg in rest {
            let Some(trimmed) = arg.strip_suffix("::") else {
                return (base, CargoFilter::Raw);
            };
            paths.push(trimmed.to_string());
        }
        if !paths.is_empty() {
            return (base, CargoFilter::Modules(paths));
        }
    }
    (runner_args.to_vec(), CargoFilter::Unfiltered)
}

fn parse_nextest_mod_expr(expr: &str) -> Option<Vec<String>> {
    let inner = expr.strip_prefix("test(/^")?.strip_suffix("::/)")?;
    if let Some(multi) = inner.strip_prefix("(?:").and_then(|s| s.strip_suffix(')')) {
        return Some(multi.split('|').map(str::to_string).collect());
    }
    Some(vec![inner.to_string()])
}

fn collapse_module_prefixes(mut paths: Vec<String>) -> Vec<String> {
    paths.sort_by(|a, b| {
        a.matches("::")
            .count()
            .cmp(&b.matches("::").count())
            .then(a.cmp(b))
    });
    let mut kept: Vec<String> = Vec::new();
    for path in paths {
        if !kept
            .iter()
            .any(|prefix| path.starts_with(&format!("{prefix}::")))
        {
            kept.push(path);
        }
    }
    kept.sort();
    kept
}
