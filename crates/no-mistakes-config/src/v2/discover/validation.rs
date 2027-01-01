use super::{check_commands, path_globs, swift_commands, targeted_triggers, NoMistakesConfig};
use crate::source_locations::ConfigPath;
use crate::v2::analysis_policy::project_sql_policy;
use anyhow::Result;
use std::path::Path;

pub(super) fn validate_v2_config(config: &NoMistakesConfig, path: &Path) -> Result<()> {
    validate_projects(config)?;
    path_globs::validate_globs(
        &config.postgres_catalog.sql_include,
        "postgresCatalog.sqlInclude",
        |index| {
            ConfigPath::default()
                .key("postgresCatalog")
                .key("sqlInclude")
                .index(index)
        },
    )?;
    path_globs::validate_globs(&config.filesystem.skip_files, "filesystem.skipFiles", |i| {
        ConfigPath::default()
            .key("filesystem")
            .key("skipFiles")
            .index(i)
    })?;
    super::super::validation_hooks::validate_runtime_tables(
        &config.postgres_catalog.runtime_tables,
    )?;
    for (index, rule) in config.rules.iter().enumerate() {
        if rule.rule.trim().is_empty() {
            anyhow::bail!("rules[{index}].rule is required");
        }
        for (project_index, project) in rule.projects.iter().enumerate() {
            if !config.projects.contains_key(project) {
                return Err(path_globs::field_error(
                    ConfigPath::default()
                        .key("rules")
                        .index(index)
                        .key("projects")
                        .index(project_index),
                    format!(
                        "rules[{index}].projects[{project_index}]: undeclared project `{project}`"
                    ),
                ));
            }
        }
        for (key, patterns) in [("include", &rule.include), ("exclude", &rule.exclude)] {
            path_globs::validate_globs(
                patterns,
                &format!("rules[{index}] ({}).{key}", rule.rule),
                |pattern| {
                    ConfigPath::default()
                        .key("rules")
                        .index(index)
                        .key(key)
                        .index(pattern)
                },
            )?;
        }
    }
    check_commands::validate(config)?;
    swift_commands::validate(&config.tests.swift)?;
    for (name, project) in &config.tests.vitest.projects {
        project.validate_vitest_setup_files(name)?;
    }
    targeted_triggers::validate(config, path)?;
    super::test_config::validate(config)?;
    super::external_config::validate(config)?;
    super::generated_sources::validate(config)?;
    path_globs::validate_playwright_selector_wrappers(&config.tests.playwright.selectors.wrappers)?;
    Ok(())
}

fn validate_projects(config: &NoMistakesConfig) -> Result<()> {
    for (name, project) in &config.projects {
        let path = ConfigPath::default().key("projects").key(name);
        for (key, patterns) in [
            ("include", &project.include),
            ("exclude", &project.exclude),
            ("routes", &project.routes),
        ] {
            path_globs::validate_globs(patterns, &format!("projects.{name}.{key}"), |index| {
                path.clone().key(key).index(index)
            })?;
        }
        for (key, patterns) in [
            ("enqueues", project.queues.enqueue_globs()),
            ("workers", project.queues.worker_globs()),
            ("waitScopes", project.queues.wait_scopes.as_slice()),
        ] {
            path_globs::validate_globs(
                patterns,
                &format!("projects.{name}.queues.{key}"),
                |index| path.clone().key("queues").key(key).index(index),
            )?;
        }
        path_globs::validate_globs(
            &project.trpc.routers,
            &format!("projects.{name}.trpc.routers"),
            |index| path.clone().key("trpc").key("routers").index(index),
        )?;
        if let Some(postgres) = &project.postgres {
            path_globs::validate_globs(
                &postgres.sql_include,
                &format!("projects.{name}.postgres.sqlInclude"),
                |index| path.clone().key("postgres").key("sqlInclude").index(index),
            )?;
        }
        if let Some(policy) = project
            .postgres
            .as_ref()
            .and_then(|postgres| postgres.unanalyzable_sql.as_deref())
            .filter(|policy| project_sql_policy(policy).is_none())
        {
            return Err(path_globs::field_error(
                path.key("postgres").key("unanalyzableSql"),
                format!("projects.{name}.postgres.unanalyzableSql: unknown policy `{policy}`; use report, advise, ignore, or legacy fail"),
            ));
        }
    }
    Ok(())
}
