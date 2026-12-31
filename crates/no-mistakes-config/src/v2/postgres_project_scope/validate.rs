use super::narrow::validate_glob;
use crate::v2::schema::NoMistakesConfig;
use anyhow::{bail, Result};

pub(super) fn project_options(config: &NoMistakesConfig) -> Result<()> {
    for (name, project) in &config.projects {
        if let Some(postgres) = &project.postgres {
            if postgres.executors.as_ref().is_some_and(|executors| {
                executors.executor_names.is_some() && executors.extra_executor_names.is_some()
            }) {
                bail!("projects.{name}.postgres.executors executorNames and extraExecutorNames cannot both be set; use extraExecutorNames to extend the defaults");
            }
            for (label, app) in &postgres.django_migrations {
                let key = format!("projects.{name}.postgres.djangoMigrations.{label}.include");
                if label.is_empty() || app.include.is_empty() {
                    bail!("{key} needs an app label and at least one migration glob");
                }
                for pattern in &app.include {
                    validate_glob(pattern, &key)?;
                }
            }
            for pattern in &postgres.sql_include {
                validate_glob(pattern, &format!("projects.{name}.postgres.sqlInclude"))?;
            }
        }
    }
    Ok(())
}
