use super::super::shared::Target;
use crate::codebase::config::VITE_CONFIG_NAMES;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use std::path::Path;

pub(super) fn vite_config(target: &Target, config: &NoMistakesConfig) -> bool {
    if !target
        .abs_file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| VITE_CONFIG_NAMES.contains(&name))
    {
        return false;
    }
    let Some(parent) = target.abs_file.parent() else {
        return false;
    };
    let parent = normalize_path(parent);
    // Vite loads the first existing default config in its search order.
    if VITE_CONFIG_NAMES
        .iter()
        .map(|name| parent.join(name))
        .find(|path| target.visible_files().contains(path))
        .as_ref()
        != Some(&target.abs_file)
    {
        return false;
    }
    let inferred = target
        .sources
        .inferred_roots_for_projects(&target.root, config.projects.values());
    config
        .projects
        .values()
        .filter(|project| project.type_.as_ref() == Some(&ProjectType::Vitejs))
        .any(|project| {
            project_root(&target.root, project.root.as_deref(), &inferred)
                .is_some_and(|root| root == parent)
        })
}

fn project_root(
    root: &Path,
    configured: Option<&str>,
    inferred: &crate::codebase::config::InferredRoots,
) -> Option<std::path::PathBuf> {
    configured
        .map(|path| normalize_path(&crate::config::resolve(root, Path::new(path))))
        .or_else(|| inferred.vitejs.as_ref().and_then(|root| root.clone()))
}
