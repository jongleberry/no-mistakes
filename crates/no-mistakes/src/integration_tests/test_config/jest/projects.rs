use super::mapper::{expand_root_dir_in_value, slash_path};
use super::materialize::{
    inherit_root_options, materialize_project, resolve_effective_root_dir, MaterializeContext,
};
use super::project_paths::resolve_project_path_configs;
use super::{parse_config, JestProjectEntry, JestRawOptions, ParentConfig};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use std::path::Path;

pub(super) fn resolve_project_entries(
    input: &ConfigProjectInput<'_>,
    root_options: &JestRawOptions,
    entries: &[JestProjectEntry],
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    let parent_root_dir =
        resolve_effective_root_dir(input.config_dir, root_options.root_dir.as_deref());
    // Jest reads an inline project without `rootDir` from the parent config file's folder.
    let context = || MaterializeContext {
        root: input.root,
        raw_config: input.raw,
        config_dir: input.config_dir,
        visible_files,
        resolver: input.resolver,
    };
    let own_path = normalize_path(input.path);
    let mut added_own = false;
    let mut projects = Vec::new();
    for entry in entries {
        match entry {
            JestProjectEntry::Inline(child) => {
                let mut merged = (**child).clone();
                if let Some(root_dir) = merged.root_dir.as_mut() {
                    let bases = [&parent_root_dir, input.config_dir, input.root];
                    match resolve_inline_root_dir(root_dir, input.config_dir, bases, visible_files)
                    {
                        Some(found) => *root_dir = found,
                        None => record_unresolved_jest_config(input.path, 1),
                    }
                }
                inherit_root_options(&mut merged, root_options, input.path, &parent_root_dir);
                projects.push(materialize_project(context(), merged)?);
            }
            JestProjectEntry::Path(raw_entry) => {
                let matched_configs = resolve_project_path_configs(
                    input.root,
                    &parent_root_dir,
                    raw_entry,
                    visible_files,
                )
                .unwrap_or_default();
                if matched_configs.is_empty() {
                    record_unresolved_jest_config(input.path, 1);
                }
                for config_path in matched_configs {
                    // The listing config is one project of its own, with nothing inherited twice.
                    if normalize_path(&config_path) == own_path {
                        if !added_own {
                            added_own = true;
                            projects.push(materialize_project(context(), root_options.clone())?);
                        }
                        continue;
                    }
                    let Ok(source) =
                        crate::integration_tests::runner_config::read_request_source(&config_path)
                    else {
                        record_unresolved_jest_config(&config_path, 1);
                        continue;
                    };
                    let child_raw = relative_slash_path(input.root, &config_path);
                    let child_input = ConfigProjectInput {
                        root: input.root,
                        framework: input.framework,
                        raw: &child_raw,
                        path: &config_path,
                        source: &source,
                        config_dir: config_path.parent().unwrap_or(input.root),
                        resolver: input.resolver,
                    };
                    projects.append(&mut parse_config(
                        &child_input,
                        visible_files,
                        Some(&ParentConfig {
                            options: root_options,
                            raw: input.raw,
                            path: input.path,
                            root_dir: &parent_root_dir,
                        }),
                    )?);
                }
            }
            JestProjectEntry::Dynamic { line } => {
                record_unresolved_jest_config(input.path, *line);
            }
        }
    }
    Ok(projects)
}

/// The folder an inline project's `rootDir` names, or `None` when a relative value
/// names no folder under any base.
///
/// Jest reads a plain relative value from the folder it is started in, which a plan cannot
/// know, so the first of `bases` holding the folder wins. The parent's `rootDir` comes
/// first: a value such as `.` exists under every base, and plans already read it from there.
/// `<rootDir>` is `config_dir` whatever the order.
fn resolve_inline_root_dir(
    raw: &str,
    config_dir: &Path,
    bases: [&Path; 3],
    visible_files: Option<&PathSet>,
) -> Option<String> {
    let expanded = expand_root_dir_in_value(raw, config_dir);
    let Some(visible) = visible_files.filter(|_| !Path::new(&expanded).is_absolute()) else {
        return Some(expanded);
    };
    bases.iter().find_map(|base| {
        let folder = normalize_path(&base.join(&expanded));
        visible
            .iter()
            .any(|file| file.starts_with(&folder))
            .then(|| slash_path(&folder))
    })
}
