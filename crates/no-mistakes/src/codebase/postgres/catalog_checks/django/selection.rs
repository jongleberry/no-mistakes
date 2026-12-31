use super::super::CatalogCheckInputs;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{postgres_project_pattern, schema::ImplicitPrimaryKey};
use anyhow::{ensure, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
pub(super) struct File {
    pub(super) projects: BTreeSet<String>,
    pub(super) path: PathBuf,
    pub label: String,
    pub key: Option<ImplicitPrimaryKey>,
    settings: (Option<String>, Option<PathBuf>),
}

pub(super) type Files = BTreeMap<String, File>;

pub(super) fn select(input: &CatalogCheckInputs<'_>) -> Result<Files> {
    let mut builder = globset::GlobSetBuilder::new();
    let mut patterns = Vec::new();
    for (project_name, project) in &input.config.projects {
        let Some(pg) = &project.postgres else {
            continue;
        };
        let settings = (
            pg.django_auth_user_model.clone(),
            pg.django_settings_path
                .as_deref()
                .map(|path| settings_path(input, project.root.as_deref(), path))
                .transpose()?,
        );
        for (label, app) in &pg.django_migrations {
            for pattern in &app.include {
                let glob = postgres_project_pattern(project.root.as_deref(), pattern);
                builder.add(
                    globset::GlobBuilder::new(&glob)
                        .literal_separator(true)
                        .build()?,
                );
                patterns.push((
                    project_name,
                    settings.clone(),
                    label,
                    app.implicit_primary_key,
                    pattern,
                    false,
                ));
            }
        }
    }
    let mut files = Files::new();
    if patterns.is_empty() {
        return Ok(files);
    }
    let globs = builder.build()?;
    let mut matches = Vec::new();
    for path in input.sources.inventory().paths().iter() {
        if !path.extension().is_some_and(|e| e == "py") || path.ends_with("__init__.py") {
            continue;
        }
        let name = relative_slash_path(input.root, path);
        globs.matches_into(&name, &mut matches);
        for &index in &matches {
            let (project, settings, label, key, _, found) = &mut patterns[index];
            *found = true;
            // Identical migration paths share replay state. They must also agree
            // on the source of the user model, just as they agree on key types.
            let file = files.entry(name.clone()).or_insert_with(|| File {
                projects: BTreeSet::new(),
                path: path.to_owned(),
                label: label.to_string(),
                key: *key,
                settings: settings.clone(),
            });
            ensure!(
                file.label == **label && file.key == *key,
                "djangoMigrations: {name} assigned to both {} and {label} or conflicting key types",
                file.label
            );
            ensure!(
                file.settings == *settings,
                "djangoMigrations: conflicting user settings for {name}"
            );
            file.projects.insert(project.to_string());
        }
    }
    for (_, _, label, _, pattern, found) in patterns {
        ensure!(
            found,
            "djangoMigrations.{label}: {pattern} matched no migration files"
        );
    }
    Ok(files)
}

pub(super) fn settings_path(
    input: &CatalogCheckInputs<'_>,
    project: Option<&str>,
    file: &str,
) -> Result<PathBuf> {
    use no_mistakes_invocation::RepoPath;
    let base = RepoPath::parse(project.unwrap_or_default())?.to_os_path(input.root);
    Ok(RepoPath::parse(file)?.to_os_path(&base))
}
