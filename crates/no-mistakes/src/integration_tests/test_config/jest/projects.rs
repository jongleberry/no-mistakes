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
use crate::integration_tests::runner_config::{record_jest_gap, record_unresolved_jest_config};
use crate::integration_tests::types::{ConfigProject, JestGap};
use anyhow::Result;
use std::path::Path;

pub(super) fn resolve_project_entries(
    input: &ConfigProjectInput<'_>,
    root_options: &JestRawOptions,
    entries: &[JestProjectEntry],
    visible_files: Option<&PathSet>,
    with_matchers: bool,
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
        with_matchers,
    };
    // Jest answers with the listing config only when it is started in that folder, and with
    // the folder's default config elsewhere. Away from the plan root, both are planned.
    let own_only = is_own_folder_only(&parent_root_dir, entries);
    let mut added_own = own_only;
    let mut projects = Vec::new();
    if own_only {
        projects.push(materialize_project(context(), root_options.clone())?);
        if normalize_path(&parent_root_dir) == normalize_path(input.root) {
            return Ok(projects);
        }
    }
    let own_path = normalize_path(input.path);
    for entry in entries {
        match entry {
            JestProjectEntry::Inline(child) => {
                let mut merged = (**child).clone();
                if let Some(raw) = merged.root_dir.take() {
                    let bases = [&parent_root_dir, input.config_dir, input.root];
                    let found =
                        resolve_inline_root_dir(&raw, input.config_dir, bases, visible_files);
                    merged.root_dir = Some(found.unwrap_or_else(|| {
                        record_jest_gap(input.path, JestGap::MissingRootDir(raw.clone()));
                        expand_root_dir_in_value(&raw, input.config_dir)
                    }));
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
                // With the listing config planned, a folder without a default config leaves
                // nothing unresolved. The next check still reports a command that cannot run it.
                if matched_configs.is_empty() && !own_only {
                    record_unresolved_jest_config(input.path, 1);
                }
                // Jest reads the folder's default config here, unless that is this config.
                if own_only
                    && !matched_configs
                        .iter()
                        .any(|path| normalize_path(path) == own_path)
                {
                    record_jest_gap(input.path, JestGap::UnrunnableFromRoot);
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
                        with_matchers,
                    )?);
                }
            }
            JestProjectEntry::Dynamic { line } => {
                record_unresolved_jest_config(input.path, *line);
            }
        }
    }
    // A dynamic sibling can own tests outside every resolved child. Keep the
    // child targets and launch the remaining candidates through the listing config.
    if !with_matchers
        && input.path.extension().is_none_or(|ext| ext != "json")
        && entries
            .iter()
            .any(|entry| matches!(entry, JestProjectEntry::Dynamic { .. }))
    {
        projects.push(materialize_project(context(), root_options.clone())?);
    }
    Ok(projects)
}

/// Whether the one entry of `entries` is the config's own `rootDir` folder, written so
/// that it is an absolute path. Started in that folder, Jest answers such a list with the
/// listing config itself. It compares the text of the entry, so `.` does not match.
fn is_own_folder_only(root_dir: &Path, entries: &[JestProjectEntry]) -> bool {
    let [JestProjectEntry::Path(raw)] = entries else {
        return false;
    };
    let expanded = expand_root_dir_in_value(raw, root_dir);
    let expanded = Path::new(&expanded);
    expanded.is_absolute() && normalize_path(expanded) == normalize_path(root_dir)
}

/// Whether a project config's own `projects` name nothing but that config, so that
/// ignoring them loses no test.
pub(super) fn names_only_itself(
    input: &ConfigProjectInput<'_>,
    root_dir: Option<&str>,
    entries: &[JestProjectEntry],
    visible_files: Option<&PathSet>,
) -> bool {
    let root_dir = resolve_effective_root_dir(input.config_dir, root_dir);
    let own_path = normalize_path(input.path);
    is_own_folder_only(&root_dir, entries)
        || entries.iter().all(|entry| {
            let JestProjectEntry::Path(raw) = entry else {
                return false;
            };
            resolve_project_path_configs(input.root, &root_dir, raw, visible_files).is_ok_and(
                |found| {
                    !found.is_empty() && found.iter().all(|path| normalize_path(path) == own_path)
                },
            )
        })
}

/// The folder an inline project's `rootDir` names, or `None` when it names no folder
/// with a visible file in it. A file is no folder.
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
    let Some(visible) = visible_files else {
        return Some(expanded);
    };
    bases.iter().find_map(|base| {
        let folder = normalize_path(&base.join(&expanded));
        visible
            .iter()
            .any(|file| file != &folder && file.starts_with(&folder))
            .then(|| slash_path(&folder))
    })
}
