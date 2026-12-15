use no_mistakes_postgres_engine::{unmatched_executors::ExecutorMatches, EmbeddedSqlOptions};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub fn check(
    rule_id: &str,
    config_file: &str,
    specifier: &str,
    profile: &EmbeddedSqlOptions,
    matched: &ExecutorMatches,
) -> Vec<RuleFinding> {
    let ctx = Context {
        rule_id,
        config_file,
        specifier,
        scanned: matched.scanned,
    };
    let mut findings = unmatched(
        &ctx,
        "executorFactoryNames",
        &profile.executor_factory_names,
        &matched.factories,
    );
    findings.extend(unmatched(
        &ctx,
        "executorTypeNames",
        &profile.executor_type_names,
        &matched.types,
    ));
    findings
}

struct Context<'a> {
    rule_id: &'a str,
    config_file: &'a str,
    specifier: &'a str,
    scanned: usize,
}

fn unmatched(
    ctx: &Context<'_>,
    option: &str,
    configured: &[String],
    matched: &BTreeSet<String>,
) -> Vec<RuleFinding> {
    configured
        .iter()
        .filter(|name| !matched.contains(*name))
        .map(|name| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: ctx.rule_id.to_string(),
            file: ctx.config_file.to_string(),
            line: 1,
            message: message(ctx, option, name),
            import: None,
            target: Some("unmatched-executor-name".to_string()),
        })
        .collect()
}

fn message(ctx: &Context<'_>, option: &str, name: &str) -> String {
    let module = if ctx.specifier.is_empty() {
        "any module".to_string()
    } else {
        format!("`{}` or its subpaths", ctx.specifier)
    };
    format!(
        "{rule}: {option} entry `{name}` was not imported from {module} in any of the {scanned} \
         file(s) this rule scanned, so queries run through it are not checked. Fix: correct the \
         spelling to match the exported name; set `importSpecifier` to the module that exports \
         it (a re-export from another path does not match; a relative import matches only when \
         it resolves into that package); or remove the entry if it is unused. This check exists because a \
         typo here silently disables the rule for that executor; set \
         `reportUnmatchedExecutorNames: false` to turn it off.",
        rule = ctx.rule_id,
        scanned = ctx.scanned,
    )
}

#[cfg(test)]
mod tests;
