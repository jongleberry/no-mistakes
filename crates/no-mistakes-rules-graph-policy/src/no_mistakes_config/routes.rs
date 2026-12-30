use super::options::{CheckRouteExpectation, Options};
use super::{context::Context, field::Field, RULE_ID};
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_impacted_checks::PreparedGenericChecks;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn lint(
    config: &NoMistakesConfig,
    tracked: &BTreeSet<String>,
    context: &Context<'_>,
) -> Result<Vec<RuleFinding>> {
    let mut applications = Vec::new();
    for (index, rule) in config.rules.iter().enumerate() {
        if !rule.enabled || rule.rule != RULE_ID {
            continue;
        }
        let opts: Options = rule.try_rule_options()?;
        if !opts.check_routes.is_empty() {
            applications.push((index, opts));
        }
    }
    if applications.is_empty() {
        return Ok(Vec::new());
    }

    let prepared = PreparedGenericChecks::new(&config.checks.commands)?;
    let defined: BTreeSet<&str> = config
        .checks
        .commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    let mut findings = Vec::new();
    for (rule_index, opts) in applications {
        let base = context
            .field("rules")
            .index(rule_index)
            .key("options")
            .key("checkRoutes");
        for (route_index, route) in opts.check_routes.iter().enumerate() {
            let route_field = base.index(route_index);
            lint_route(
                &route_field,
                route,
                &prepared,
                &defined,
                tracked,
                context,
                &mut findings,
            )?;
        }
    }
    Ok(findings)
}

fn lint_route(
    route_field: &Field,
    route: &CheckRouteExpectation,
    prepared: &PreparedGenericChecks<'_>,
    defined: &BTreeSet<&str>,
    tracked: &BTreeSet<String>,
    context: &Context<'_>,
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    let mut has_unknown = false;
    for (key, names) in [
        ("expect", route.expect.as_deref().unwrap_or(&[])),
        ("include", &route.include),
        ("forbid", &route.forbid),
    ] {
        has_unknown |= check_known_names(&route_field.key(key), names, defined, context, findings);
    }

    for (file_index, file) in route.files.iter().enumerate() {
        let file_field = route_field.key("files").index(file_index);
        let Some(repo_path) = RepoPath::parse(file).ok().filter(|path| !path.is_root()) else {
            findings.push(context.finding(
                &file_field,
                format!(": invalid repository-relative path `{file}`"),
            ));
            continue;
        };
        let normalized = repo_path.as_str();
        let exists = tracked.contains(normalized);
        if !exists && !route.allow_missing {
            findings.push(context.finding(&file_field, format!(": missing file `{file}`")));
            continue;
        }
        if has_unknown {
            continue;
        }
        let missing = if exists {
            BTreeSet::new()
        } else {
            BTreeSet::from([normalized.to_string()])
        };
        let matched = prepared.evaluate_files(
            &[normalized.to_string()],
            &missing,
            route.skip_always,
            |candidate, set| Ok(set.is_match(candidate)),
        )?;
        let actual: BTreeSet<&str> = matched
            .iter()
            .filter(|check| {
                route.programs.is_empty()
                    || check
                        .command
                        .first()
                        .is_some_and(|p| route.programs.iter().any(|allowed| allowed == p))
            })
            .map(|check| check.name.as_str())
            .collect();
        compare_expectations(&file_field, file, route, &actual, context, findings);
    }
    Ok(())
}

fn check_known_names(
    list_field: &Field,
    names: &[String],
    defined: &BTreeSet<&str>,
    context: &Context<'_>,
    findings: &mut Vec<RuleFinding>,
) -> bool {
    let mut unknown = false;
    for (index, name) in names.iter().enumerate() {
        if !defined.contains(name.as_str()) {
            findings.push(context.finding(
                &list_field.index(index),
                format!(": unknown check `{name}` in `checks.commands`"),
            ));
            unknown = true;
        }
    }
    unknown
}

fn compare_expectations(
    file_field: &Field,
    file: &str,
    route: &CheckRouteExpectation,
    actual: &BTreeSet<&str>,
    context: &Context<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    if let Some(expect) = &route.expect {
        let expected: BTreeSet<&str> = expect.iter().map(String::as_str).collect();
        if *actual != expected {
            findings.push(context.finding(
                file_field,
                format!(
                    ": check route mismatch for `{file}`: expected [{}], got [{}]",
                    join_names(&expected),
                    join_names(actual)
                ),
            ));
        }
    }
    let missing_required: BTreeSet<&str> = route
        .include
        .iter()
        .map(String::as_str)
        .filter(|name| !actual.contains(*name))
        .collect();
    if !missing_required.is_empty() {
        findings.push(context.finding(
            file_field,
            format!(
                ": check route for `{file}` missing required check(s) [{}] (got [{}])",
                join_names(&missing_required),
                join_names(actual)
            ),
        ));
    }
    let triggered_forbidden: BTreeSet<&str> = route
        .forbid
        .iter()
        .map(String::as_str)
        .filter(|name| actual.contains(*name))
        .collect();
    if !triggered_forbidden.is_empty() {
        findings.push(context.finding(
            file_field,
            format!(
                ": check route for `{file}` triggered forbidden check(s) [{}] (got [{}])",
                join_names(&triggered_forbidden),
                join_names(actual)
            ),
        ));
    }
}

fn join_names(names: &BTreeSet<&str>) -> String {
    names.iter().copied().collect::<Vec<_>>().join(", ")
}
