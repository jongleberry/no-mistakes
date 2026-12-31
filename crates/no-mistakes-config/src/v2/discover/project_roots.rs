use super::{ConfigDocument, NoMistakesConfig};
use crate::source_locations::ConfigPath;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// A project root names one folder, so one spelled like a glob has to exist: nothing
/// would match it, and every check scoped to the project would go quiet.
///
/// Only loading the active config checks this. An older revision that is parsed for a
/// comparison may name a folder that is gone.
pub(super) fn validate(
    root: &Path,
    config: &NoMistakesConfig,
    documents: &[ConfigDocument],
) -> Result<()> {
    let tests = &config.tests;
    for (setting, folders) in [
        ("tests.go.modules", &tests.go.modules),
        ("tests.python.packages", &tests.python.packages),
        ("tests.php.apps", &tests.php.apps),
        ("tests.rails.apps", &tests.rails.apps),
        ("tests.rust.packages", &tests.rust.packages),
        ("tests.java.packages", &tests.java.packages),
        ("tests.kotlin.packages", &tests.kotlin.packages),
        ("tests.elixir.apps", &tests.elixir.apps),
        ("tests.dart.packages", &tests.dart.packages),
        ("tests.swift.packages", &tests.swift.packages),
    ] {
        for folder in folders {
            crate::require_in_root(root, Path::new(folder), setting)?;
        }
    }
    for (name, project) in &config.projects {
        if !project.auto_import_declarations.is_empty() {
            // Framework roots need the request inventory. Validate those at
            // catalog construction, after the planner has inferred the base.
            use crate::v2::schema::ProjectType;
            if project.root.is_some()
                || !matches!(
                    project.type_,
                    Some(ProjectType::Nextjs | ProjectType::Remix | ProjectType::Vitejs)
                )
            {
                let base = RepoPath::resolve_os_path(root, project.root.as_deref().unwrap_or("."));
                project.declaration_paths(root, name, &base)?;
            }
        }
        let Some(folder) = project.root.as_deref().map(str::trim) else {
            continue;
        };
        if !project.routes.is_empty()
            && project
                .type_
                .as_ref()
                .is_none_or(|kind| kind == &crate::v2::schema::ProjectType::Server)
        {
            crate::require_in_root(root, Path::new(folder), &format!("projects.{name}.root"))?;
        }
        if !folder.contains(['*', '?', '[', ']', '{', '}'])
            || RepoPath::resolve_os_path(root, folder).is_dir()
        {
            continue;
        }
        let error = super::path_globs::field_error(
            ConfigPath::default().key("projects").key(name).key("root"),
            format!(
                "projects.{name}.root: `{folder}` is not an existing folder. A project root is one folder, not a glob; add one project for each folder"
            ),
        );
        return Err(super::fragment_validation::locate(
            error,
            &config.config_provenance,
            documents,
        ));
    }
    Ok(())
}

impl crate::v2::schema::Project {
    /// Validate configured declarations relative to the effective project root.
    pub fn declaration_paths(
        &self,
        root: &Path,
        name: &str,
        base: &Path,
    ) -> Result<Vec<std::path::PathBuf>> {
        self.auto_import_declarations
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let path = RepoPath::resolve_os_path(base, file);
                crate::require_in_root(
                    root,
                    &path,
                    &format!("projects.{name}.autoImportDeclarations[{index}] ({file})"),
                )?;
                Ok(no_mistakes_rule_kernel::paths::normalize_path(&path))
            })
            .collect()
    }
}
