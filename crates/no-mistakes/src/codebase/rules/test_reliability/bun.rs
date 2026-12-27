use super::{Inputs, RuleContext, Shape, TEST_NO_RETRIES};
use crate::codebase::ts_source::relative_slash_path;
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
    let configs: BTreeMap<_, _> = inputs
        .files
        .iter()
        .filter(|path| is_config(path))
        .filter_map(|path| Some((path.parent()?, path)))
        .collect();
    if configs.is_empty() {
        return out;
    }
    // Resolve before filtering configs so an excluded nested file still shadows its parent.
    let mut inherited = BTreeSet::new();
    for file in files {
        let Some(ts) = facts.ts.get(file) else {
            continue;
        };
        if !ts
            .test_reliability
            .iter()
            .any(|loc| matches!(loc.shape, Shape::BunDefault))
        {
            continue;
        }
        if let Some(config) = file.ancestors().find_map(|dir| configs.get(dir)) {
            inherited.insert(*config);
        }
    }
    for path in files.iter().filter(|path| inherited.contains(*path)) {
        let relative = relative_slash_path(inputs.root, path);
        ctx.audit.checked(path);
        let Some(retry) = facts.bun_configs.retry(path, inputs.sources) else {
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
        if let Err(reason) = retry.count {
            let message = format!("Cannot determine Bun test.retry because {reason}. Use a numeric retry count under [test] in valid TOML.");
            out.unanalyzable(
                ctx.unread.policy,
                ctx.finding(&relative, &location, "unanalyzable", message),
            );
        } else {
            out.findings
                .push(ctx.finding(&relative, &location, target, message));
        }
    }
    out
}
