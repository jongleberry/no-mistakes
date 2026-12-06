use super::{RuleValidator, ValidationContext};
use crate::codebase::rules;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{globs, globs_at, invalid, option};

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (
        rules::no_git_identity_mutation::RULE_ID,
        no_git_identity_mutation,
    ),
    (
        rules::production_dependency_declarations::RULE_ID,
        production_dependency_declarations,
    ),
    (
        rules::required_entrypoint_reachability::RULE_ID,
        required_entrypoint_reachability,
    ),
    (rules::required_local_docs::RULE_ID, required_local_docs),
    (
        rules::server_route_client_boundary::RULE_ID,
        server_route_client_boundary,
    ),
    (rules::strict_package_layout::RULE_ID, strict_package_layout),
];

fn no_git_identity_mutation(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::no_git_identity_mutation::Options = rule.strict_rule_options()?;
    globs(&rule.rule, "excludePaths", &options.exclude_paths, |p| p)?;
    globs(
        &rule.rule,
        "conditionallyAllowedWorkflows",
        &options.conditionally_allowed_workflows,
        |p| p,
    )
}

fn production_dependency_declarations(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::production_dependency_declarations::Options = rule.strict_rule_options()?;
    require_entries(rule, "workspaceRoots", &options.workspace_roots)?;
    globs(
        &rule.rule,
        "testFilePatterns",
        &options.test_file_patterns,
        |p| p,
    )
}

fn required_entrypoint_reachability(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::required_entrypoint_reachability::Options = rule.strict_rule_options()?;
    require_entries(rule, "sourceGlobs", &options.source_globs)?;
    require_entries(rule, "entrypoints", &options.entrypoints)?;
    globs(
        &rule.rule,
        "sourceGlobs",
        &options.source_globs,
        |pattern| pattern.trim_start_matches("./"),
    )
}

fn required_local_docs(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::required_local_docs::Options = rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "testExcludePatterns",
        &options.test_exclude_patterns,
        |p| p,
    )
}

fn server_route_client_boundary(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::server_route_client_boundary::Options = rule.strict_rule_options()?;
    use rules::server_route_client_boundary::{compile_exclude_glob, normalize_exclude};
    for (index, pattern) in options.excludes.iter().enumerate() {
        compile_exclude_glob(normalize_exclude(pattern))
            .map_err(|error| invalid(&rule.rule, option("excludes").index(index), error))?;
    }
    Ok(())
}

fn strict_package_layout(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::strict_package_layout::Options = rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "testFilePatterns",
        &options.test_file_patterns,
        |p| p,
    )?;
    for (index, package) in options.packages.iter().enumerate() {
        globs_at(
            &rule.rule,
            option("packages").index(index).key("testFilePatterns"),
            package.test_file_patterns.as_deref().unwrap_or_default(),
            |p| p,
        )?;
    }
    Ok(())
}

fn require_entries(rule: &RuleDef, key: &str, values: &[String]) -> Result<()> {
    if values.is_empty() {
        return Err(invalid(
            &rule.rule,
            option(key),
            "must contain at least one entry",
        ));
    }
    Ok(())
}
