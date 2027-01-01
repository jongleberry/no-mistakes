use super::{Inputs, RuleContext, Shape, TEST_NO_RETRIES};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_testing::test_reliability::{finding_details, native};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn is_config(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "bunfig.toml")
}

pub(super) fn diagnostics(
    inputs: &Inputs<'_>,
    files: &[PathBuf],
    ctx: &RuleContext<'_>,
) -> AnalysisDiagnostics {
    let mut out = AnalysisDiagnostics::default();
    let Some(facts) = inputs.facts.filter(|_| ctx.id == TEST_NO_RETRIES) else {
        return out;
    };
    let mut registrations = Vec::new();
    for file in files {
        let Some(ts) = facts.ts.get(file) else {
            continue;
        };
        let mut definite = false;
        let mut uncertain = Vec::new();
        for location in &ts.test_reliability {
            match location.shape {
                Shape::BunDefault => definite = true,
                Shape::BunDefaultUncertain => uncertain.push(location.line),
                _ => {}
            }
        }
        if definite || !uncertain.is_empty() {
            registrations.push((file, definite, uncertain));
        }
    }
    if registrations.is_empty() {
        return out;
    }
    let config_paths = facts.bun_configs.configs(inputs.sources);
    if config_paths.is_empty() {
        return out;
    }
    let mut tests = Vec::new();
    for (file, definite, uncertain) in registrations {
        let configs: Vec<_> = file
            .ancestors()
            .skip(1)
            .take_while(|directory| directory.starts_with(inputs.root))
            .filter_map(|directory| config_paths.get(directory).cloned())
            .collect();
        if !configs.is_empty() {
            tests.push((file, definite, uncertain, configs));
        }
    }
    if tests.is_empty() {
        return out;
    }
    let candidates: BTreeSet<PathBuf> = tests
        .iter()
        .flat_map(|(_, _, _, configs)| configs.iter().cloned())
        .collect();
    let applicable: BTreeMap<_, _> = candidates
        .into_iter()
        .filter_map(|path| {
            let retry = facts.bun_configs.retry(&path, inputs.sources)?;
            over_or_unreadable(&retry.count, ctx.max_retries).then_some((path, retry))
        })
        .collect();
    if applicable.is_empty() {
        return out;
    }
    let mut report_configs = BTreeMap::<String, PathBuf>::new();
    let mut uncertain_reports = BTreeSet::<(String, usize)>::new();
    for (file, definite, uncertain, configs) in tests {
        let applicable_configs: Vec<_> = configs
            .into_iter()
            .filter(|path| applicable.contains_key(path.as_path()))
            .collect();
        if applicable_configs.is_empty() {
            continue;
        }
        if definite {
            for config in applicable_configs {
                report_configs
                    .entry(relative_slash_path(inputs.root, &config))
                    .or_insert(config);
            }
        }
        for line in uncertain {
            uncertain_reports.insert((relative_slash_path(inputs.root, file), line));
        }
    }
    for (relative, path) in report_configs {
        ctx.audit.checked(&path);
        let Some(retry) = applicable.get(&path) else {
            continue;
        };
        let location = native::make_location(
            Shape::Retry("Bun test.retry", retry.count.as_ref().ok().copied()),
            retry.line,
        );
        let Some((target, message)) = finding_details(&location, ctx.id, ctx.max_retries) else {
            continue;
        };
        if ctx.suppress_path(&relative) {
            continue;
        }
        let note = start_note(inputs.root, &path);
        if let Err(reason) = &retry.count {
            let message = format!("Cannot determine Bun test.retry because {reason}. Use a numeric retry count under [test] in valid TOML.{note}");
            out.unanalyzable(
                ctx.unread.policy,
                ctx.finding(&relative, &location, "unanalyzable", message),
            );
        } else {
            out.findings.push(ctx.finding(
                &relative,
                &location,
                target,
                format!("{message}{note}"),
            ));
        }
    }
    for (relative, line) in uncertain_reports {
        if ctx.suppress_path(&relative) {
            continue;
        }
        let location = native::make_location(Shape::BunDefaultUncertain, line);
        let message = format!(
            "Cannot determine whether Bun test options override an inherited retry count: the options may set `retry`, and a `bunfig.toml` that could apply when `bun test` starts in its directory is unreadable or above the cap of {}. Pass the callback and options separately. Use an object literal or an unchanged same-file `const` for options. For a timeout, use a numeric literal or `{{ timeout: value }}`.",
            ctx.max_retries
        );
        out.unanalyzable(
            ctx.unread.policy,
            ctx.finding(&relative, &location, "unanalyzable", message),
        );
    }
    out
}

fn over_or_unreadable(count: &Result<u64, String>, max_retries: u64) -> bool {
    count.is_err() || count.as_ref().is_ok_and(|count| *count > max_retries)
}

fn start_note(root: &Path, config: &Path) -> String {
    let Some(directory) = config.parent() else {
        return String::new();
    };
    let relative = relative_slash_path(root, directory);
    if relative.is_empty() {
        " It applies when `bun test` starts in the repository root.".to_string()
    } else {
        format!(" It applies when `bun test` starts in `{relative}`.")
    }
}
