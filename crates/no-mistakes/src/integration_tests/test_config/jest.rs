use crate::fx::PathSet;
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::runner_config::record_jest_gap;
use crate::integration_tests::types::{ConfigProject, JestGap};
use anyhow::Result;
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod assignment_tests;
pub(super) mod ast;
mod ast_extract;
#[doc(hidden)]
pub mod babel;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod condition_tests;
pub(crate) mod docblock;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod extglob_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod factory_tests;
mod json;
mod judged;
#[doc(hidden)]
pub mod mapper;
mod matchers;
mod materialize;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod matrix_tests;
mod options;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod precision_tests;
mod project_paths;
mod projects;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod spelling_tests;
mod test_match;
mod test_match_ordered;
mod test_match_syntax;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub(super) use options::{JestOption, JestProjectEntry, JestRawOptions};

pub(in crate::integration_tests) fn parse_config_input(
    input: &ConfigProjectInput<'_>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    parse_config(input, visible_files, None, false)
}

/// [`parse_config_input`] for rules, including rule-only Jest matchers.
pub(in crate::integration_tests) fn parse_json_rule_input(
    input: &ConfigProjectInput<'_>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    parse_config(input, visible_files, None, true)
}

/// [`parse_config_input`] for rules, for a config that the caller has parsed. One that is
/// only partly read is one project with the options that are written in the file.
pub(in crate::integration_tests) fn parse_program_input(
    input: &ConfigProjectInput<'_>,
    program: &oxc_ast::ast::Program<'_>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    let mut options = ast::parse_program_options(program, input.source, input.path, input)?;
    if options.written.is_some() {
        options.projects = None;
    }
    projects_from_options(input, options, visible_files, None, true)
}

/// The config that lists the one being read in its `projects`.
struct ParentConfig<'a> {
    options: &'a JestRawOptions,
    raw: &'a str,
    path: &'a Path,
    root_dir: &'a Path,
}

/// Jest expands `projects` once, so a config read as a project is one project with its
/// other options, whatever its own `projects` says.
fn parse_config(
    input: &ConfigProjectInput<'_>,
    visible_files: Option<&PathSet>,
    parent: Option<&ParentConfig<'_>>,
    with_matchers: bool,
) -> Result<Vec<ConfigProject>> {
    let parse_path = if input.path.extension().is_some() {
        input.path.to_path_buf()
    } else {
        input.config_dir.join(input.raw)
    };
    let options = if parse_path.extension().and_then(|ext| ext.to_str()) == Some("json") {
        json::parse_json_options(&parse_path, input.source)?
    } else {
        crate::integration_tests::runner_config::with_program(
            &parse_path,
            input.source,
            |program, source| ast::parse_program_options(program, source, &parse_path, input),
        )??
    };
    projects_from_options(input, options, visible_files, parent, with_matchers)
}

fn projects_from_options(
    input: &ConfigProjectInput<'_>,
    mut options: JestRawOptions,
    visible_files: Option<&PathSet>,
    parent: Option<&ParentConfig<'_>>,
    with_matchers: bool,
) -> Result<Vec<ConfigProject>> {
    // `--config` on a project file that has `projects` would run those instead of it.
    use no_mistakes_testing_engine::vitest_project_merge::RunConfig;
    let mut run_config = parent.map(|p| RunConfig::AlsoReads(p.raw.to_string()));
    if let Some(parent) = parent {
        materialize::inherit_root_options(
            &mut options,
            parent.options,
            parent.path,
            parent.root_dir,
        );
        if let Some(own) = options.projects.as_deref().filter(|own| !own.is_empty()) {
            run_config = Some(RunConfig::LaunchWith(parent.raw.to_string()));
            let root_dir = options.root_dir.as_deref();
            if !projects::names_only_itself(input, root_dir, own, visible_files) {
                record_jest_gap(input.path, JestGap::IgnoredProjects);
            }
        }
    } else if let Some(entries) = options.projects.clone() {
        return projects::resolve_project_entries(
            input,
            &options,
            &entries,
            visible_files,
            with_matchers,
        );
    }
    let mut project = materialize::materialize_project(
        materialize::MaterializeContext {
            root: input.root,
            raw_config: input.raw,
            config_dir: input.config_dir,
            visible_files,
            resolver: input.resolver,
            with_matchers,
        },
        options,
    )?;
    let own_imported = project
        .run_config
        .take()
        .map(|rc| rc.imported_configs().to_vec())
        .unwrap_or_default();
    project.run_config = RunConfig::with_imported(run_config, own_imported);
    Ok(vec![project])
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
fn parse_one(raw: &str, source: &str, visible: &[&str]) -> ConfigProject {
    parse_with_visible(raw, source, Some(visible))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
fn parse_with_visible(raw: &str, source: &str, visible: Option<&[&str]>) -> ConfigProject {
    use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
    use crate::integration_tests::types::Framework;
    let root = Path::new("/repo");
    let fixture_path = |rel: &str| {
        no_mistakes_invocation::RepoPath::parse(rel)
            .unwrap()
            .to_os_path(root)
    };
    let files = visible.map(|items| {
        items
            .iter()
            .copied()
            .map(fixture_path)
            .collect::<crate::fx::PathSet>()
    });
    let empty = crate::fx::PathSet::default();
    let path = fixture_path(raw);
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, files.as_ref().unwrap_or(&empty));
    let input = ConfigProjectInput {
        root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir: root,
        resolver: &resolver,
    };
    parse_config_input(&input, files.as_ref())
        .unwrap()
        .remove(0)
}
