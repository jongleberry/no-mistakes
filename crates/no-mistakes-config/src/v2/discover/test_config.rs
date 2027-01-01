mod python;
use super::path_globs::{field_error, validate_globs};
use super::NoMistakesConfig;
use crate::source_locations::ConfigPath;
use crate::v2::schema::{RouteCoverageSource, TestPlanEnvironment, TestPlanLimit};
use anyhow::Result;

pub fn compile_runner_glob(label: &str, pattern: &str) -> Result<globset::Glob, String> {
    use no_mistakes_rule_kernel::paths::without_dot_slash;

    globset::Glob::new(without_dot_slash(pattern)).map_err(|error| {
        format!(
            "{label}: contains invalid glob `{pattern}`: {}. Fix the glob syntax or remove this entry.",
            error.kind()
        )
    })
}

fn validate_runner_glob(field: ConfigPath, pattern: &str) -> Result<()> {
    compile_runner_glob(&field.to_string(), pattern)
        .map(|_| ())
        .map_err(|message| field_error(field, message))
}

pub(super) fn validate(config: &NoMistakesConfig) -> Result<()> {
    use crate::v2::schema::StringOrList;
    python::validate(config)?;
    for (runner, configs) in [
        ("vitest", &config.tests.vitest.configs),
        ("jest", &config.tests.jest.configs),
        ("playwright", &config.tests.playwright.configs),
        ("bun", &config.tests.bun.configs),
    ] {
        let field = ConfigPath::default()
            .key("tests")
            .key(runner)
            .key("configs");
        match configs {
            Some(StringOrList::One(pattern)) => validate_runner_glob(field, pattern)?,
            Some(StringOrList::Many(patterns)) => {
                for (index, pattern) in patterns.iter().enumerate() {
                    validate_runner_glob(field.clone().index(index), pattern)?;
                }
            }
            None => {}
        }
    }
    let impact = &config.tests.impact;
    let path = ConfigPath::default().key("tests").key("impact");
    for (name, patterns) in [
        ("registries", &impact.registries),
        ("alwaysIncludeTests", &impact.always_include_tests),
    ] {
        validate_paths(patterns, &path.clone().key(name))?;
    }
    let playwright = &config.tests.playwright;
    let path = ConfigPath::default().key("tests").key("playwright");
    for (name, patterns) in [
        ("testInclude", &playwright.test_include),
        ("testExclude", &playwright.test_exclude),
        ("selectorInclude", &playwright.selector_include),
        ("selectorExclude", &playwright.selector_exclude),
    ] {
        validate_paths(patterns, &path.clone().key(name))?;
    }
    validate_sources(&playwright.route_coverage_sources, &path)?;
    for (index, helper) in playwright.http_client_helpers.iter().enumerate() {
        if let Some(name) = helper.empty_field() {
            let field = path.key("httpClientHelpers").index(index).key(name);
            return Err(field_error(
                field.clone(),
                format!("{field} must not be empty"),
            ));
        }
    }
    for (name, app) in &playwright.apps {
        validate_sources(
            &app.route_coverage_sources,
            &path.clone().key("apps").key(name),
        )?;
    }
    validate_projects(config)
}

fn validate_projects(config: &NoMistakesConfig) -> Result<()> {
    let tests = &config.tests;
    for (runner, projects) in [
        ("vitest", &tests.vitest.projects),
        ("playwright", &tests.playwright.projects),
        ("jest", &tests.jest.projects),
        ("bun", &tests.bun.projects),
        ("node", &tests.node.projects),
        ("swift", &tests.swift.projects),
    ] {
        for (name, policy) in projects {
            let path = ConfigPath::default().key("tests").key(runner);
            let path = path.key("projects").key(name);
            validate_paths(&policy.include, &path.clone().key("include"))?;
            validate_paths(&policy.exclude, &path.key("exclude"))?;
        }
    }
    let path = ConfigPath::default().key("tests").key("dotnet");
    for (name, project) in &tests.dotnet.projects {
        let path = path.clone().key("projects").key(name);
        validate_paths(&project.include, &path.clone().key("include"))?;
        validate_paths(&project.exclude, &path.key("exclude"))?;
    }
    Ok(())
}

pub(super) fn validate_paths(patterns: &[String], field: &ConfigPath) -> Result<()> {
    validate_globs(patterns, &field.to_string(), |index| {
        field.clone().index(index)
    })
}

fn validate_sources(sources: &[RouteCoverageSource], base: &ConfigPath) -> Result<()> {
    for (index, source) in sources.iter().enumerate() {
        let path = base.clone().key("routeCoverageSources").index(index);
        if let Some(field) = source.empty_required_field() {
            let field = path.key(field);
            return Err(field_error(
                field.clone(),
                format!("{field} must not be empty"),
            ));
        }
        validate_paths(&source.include, &path.clone().key("include"))?;
        if let Some((index, route)) = source.first_noncanonical_route() {
            let field = path.key("routes").index(index);
            return Err(field_error(
                field.clone(),
                format!("{field} requires an exact canonical route identifier: {route}"),
            ));
        }
        let helpers = path.key("helpers");
        for (index, helper) in source.helpers.iter().enumerate() {
            if let Some(name) = helper.empty_field() {
                let field = helpers.index(index).key(name);
                return Err(field_error(
                    field.clone(),
                    format!("{field} must not be empty"),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn validate_environment(
    environment: &TestPlanEnvironment,
    base: &ConfigPath,
) -> Result<()> {
    validate_paths(&environment.include, &base.clone().key("include"))?;
    validate_paths(&environment.exclude, &base.clone().key("exclude"))?;
    validate_limit(environment.limit.as_ref(), base)?;
    for (index, group) in environment.groups.iter().enumerate() {
        validate_limit(
            group.limit.as_ref(),
            &base.clone().key("groups").index(index),
        )?;
    }
    Ok(())
}

fn validate_limit(limit: Option<&TestPlanLimit>, base: &ConfigPath) -> Result<()> {
    let Some(percent) = limit.and_then(|limit| limit.percent.as_ref()) else {
        return Ok(());
    };
    if percent
        .value()
        .is_some_and(|value| (0.0..=100.0).contains(&value))
    {
        return Ok(());
    }
    let field = base.clone().key("limit").key("percent");
    Err(field_error(
        field.clone(),
        format!("{field}: invalid percentage {percent:?}; use a number from 0 to 100 or a percentage such as `25%`"),
    ))
}
