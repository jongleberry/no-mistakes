use crate::fx::PathSet;
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::runner_config::record_jest_gap;
use crate::integration_tests::types::{
    ConfigProject, DeclaredDeadlines, JestGap, UnreadJestOption, VitestSetupDependency,
};
use anyhow::Result;
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod assignment_tests;
mod ast;
mod ast_extract;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod extglob_tests;
mod json;
mod judged;
pub(crate) mod mapper;
mod matchers;
mod materialize;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod matrix_tests;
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

#[derive(Default, Clone)]
pub(super) struct JestRawOptions {
    pub(super) display_name: Option<String>,
    pub(super) root_dir: Option<String>,
    pub(super) roots: Option<Vec<String>>,
    pub(super) test_match: Option<Vec<String>>,
    pub(super) test_match_has_dynamic: bool,
    pub(super) test_regex_has_dynamic: bool,
    pub(super) test_regex: Option<Vec<String>>,
    pub(super) test_path_ignore_patterns: Option<Vec<String>>,
    pub(super) setup_files: Vec<VitestSetupDependency>,
    pub(super) global_setup: Vec<VitestSetupDependency>,
    pub(super) module_name_mapper: Vec<(String, Vec<String>)>,
    pub(super) deadlines: DeclaredDeadlines,
    pub(super) projects: Option<Vec<JestProjectEntry>>,
    pub(super) unread: Vec<UnreadJestOption>,
}

impl JestRawOptions {
    /// A later value of an option replaces an earlier one that could not be read.
    fn set_unread(&mut self, key: &'static str, at: Option<(&Path, u32)>) {
        self.unread.retain(|unread| unread.key != key);
        self.unread.extend(at.map(|(path, line)| UnreadJestOption {
            key,
            path: path.to_path_buf(),
            line,
        }));
    }
}

#[derive(Clone)]
pub(super) enum JestProjectEntry {
    Inline(Box<JestRawOptions>),
    Path(String),
    Dynamic { line: u32 },
}

pub(in crate::integration_tests) fn parse_config_input(
    input: &ConfigProjectInput<'_>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    parse_config(input, visible_files, None)
}

/// [`parse_config_input`] for a config that the caller has parsed.
pub(in crate::integration_tests) fn parse_program_input(
    input: &ConfigProjectInput<'_>,
    program: &oxc_ast::ast::Program<'_>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<ConfigProject>> {
    let options = ast::parse_program_options(program, input.source, input.path, input.resolver)?;
    projects_from_options(input, options, visible_files, None)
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
            |program, source| {
                ast::parse_program_options(program, source, &parse_path, input.resolver)
            },
        )??
    };
    projects_from_options(input, options, visible_files, parent)
}

fn projects_from_options(
    input: &ConfigProjectInput<'_>,
    mut options: JestRawOptions,
    visible_files: Option<&PathSet>,
    parent: Option<&ParentConfig<'_>>,
) -> Result<Vec<ConfigProject>> {
    // `--config` on a project file that has `projects` would run those instead of it.
    let mut run_config = None;
    if let Some(parent) = parent {
        materialize::inherit_root_options(
            &mut options,
            parent.options,
            parent.path,
            parent.root_dir,
        );
        if let Some(own) = options.projects.as_deref().filter(|own| !own.is_empty()) {
            run_config = Some(parent.raw);
            let root_dir = options.root_dir.as_deref();
            if !projects::names_only_itself(input, root_dir, own, visible_files) {
                record_jest_gap(input.path, JestGap::IgnoredProjects);
            }
        }
    } else if let Some(entries) = options.projects.clone() {
        return projects::resolve_project_entries(input, &options, &entries, visible_files);
    }
    let mut project = materialize::materialize_project(
        materialize::MaterializeContext {
            root: input.root,
            raw_config: input.raw,
            config_dir: input.config_dir,
            visible_files,
            resolver: input.resolver,
        },
        options,
    )?;
    if let Some(raw) = run_config {
        project.run_config = Some(raw.to_string());
    }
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
