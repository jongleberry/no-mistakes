use super::merge::default_include;
use crate::integration_tests::types::VitestSetupDependency;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod any_folder;
mod include_gap;
mod validate;
pub(in crate::integration_tests::test_config) use include_gap::IncludeGap;
#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct Options {
    pub(super) plugins_declared: bool,
    pub(super) unread_storybook: Option<PathBuf>,
    pub(super) storybook: Option<Vec<super::storybook::Plugin>>,
    pub(super) conditions: no_mistakes_testing_engine::vitest_project_merge::VitestConditions,
    pub(in crate::integration_tests::test_config) test_aliases: RuntimeAliases,
    pub(in crate::integration_tests::test_config) aliases: RuntimeAliases,
    pub(super) enabled: Option<Result<bool, ()>>,
    pub(super) suites: super::suites::Suites,
    pub(in crate::integration_tests::test_config) concurrent: Option<bool>,
    pub(in crate::integration_tests::test_config) deadlines:
        crate::integration_tests::types::DeclaredDeadlines,
    pub(in crate::integration_tests::test_config) name: Option<String>,
    // Vitest globs from test.dir but resolves setup modules and aliases from root.
    pub(super) discovery_dir: Option<Result<Option<PathBuf>, ()>>,
    pub(super) shadowed_root: Option<(Option<PathBuf>, bool)>,
    pub(in crate::integration_tests::test_config) root: Option<PathBuf>,
    pub(in crate::integration_tests::test_config) include: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) exclude: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) setup_files: Option<Vec<VitestSetupDependency>>,
    pub(in crate::integration_tests::test_config) global_setup: Option<Vec<VitestSetupDependency>>,
    pub(in crate::integration_tests::test_config) workers_pool: Option<bool>,
    pub(in crate::integration_tests::test_config) workers_pool_inputs:
        Option<super::project_arrays::WorkersPoolInputs>,
    pub(in crate::integration_tests::test_config) workers_plugin_inputs:
        Option<super::project_arrays::WorkersPluginInputs>,
    pub(in crate::integration_tests::test_config) modules: super::modules::Modules,
    pub(in crate::integration_tests::test_config) setup_files_cleared: bool,
    pub(in crate::integration_tests::test_config) global_setup_cleared: bool,
    /// A nested `test` object owns setup fields, including when it arrives
    /// through a supported static object spread.
    pub(in crate::integration_tests::test_config) nested_test_scope: bool,
    /// Whether an inline project inherits root setup fields, opts out, or
    /// inherits setup fields from another static config source.
    pub(in crate::integration_tests::test_config) extends: Option<Extends>,
    /// SDK outer-project inheritance, independent of legacy setup planning.
    pub(in crate::integration_tests::test_config) deadline_extends: Option<Extends>,
    /// Standalone `test.projects` config paths are independent of the aggregate
    /// config and resolve relative settings against `config_base`.
    pub(in crate::integration_tests::test_config) standalone_config: bool,
    pub(in crate::integration_tests::test_config) standalone_config_path: Option<PathBuf>,
    pub(in crate::integration_tests::test_config) config_base: Option<PathBuf>,
    pub(in crate::integration_tests::test_config) unresolved_entry: bool,
    pub(in crate::integration_tests::test_config) incomplete_projects: bool,
    pub(in crate::integration_tests::test_config) include_gap: IncludeGap,
    pub(in crate::integration_tests::test_config) hidden_fields: bool,
    /// An unread spread can hold a `root`, which moves every pattern.
    pub(in crate::integration_tests::test_config) hidden_root: bool,
    /// The config around this project has such a spread, so it moves the project too.
    pub(in crate::integration_tests::test_config) moved_root: bool,
    /// An unread spread can replace such a field that was read before it.
    pub(in crate::integration_tests::test_config) replaced_fields: bool,
    /// A list in `exclude` changes after its value was read, so no test is proven to
    /// be left in, and none to be left out by that list.
    pub(in crate::integration_tests::test_config) unread_exclude: bool,
    /// What each list took from names, until the names that change are known.
    pub(in crate::integration_tests::test_config) alias_sources: Vec<ListSource>,
    pub(in crate::integration_tests::test_config) test_alias_sources: Vec<ListSource>,
    pub(in crate::integration_tests::test_config) include_sources: Vec<ListSource>,
    pub(in crate::integration_tests::test_config) exclude_sources: Vec<ListSource>,
    /// `root` is not proven, so the patterns can belong to another folder. A `root`
    /// next to it is the best guess.
    pub(in crate::integration_tests::test_config) unread_root: bool,
    /// Rules judge only the proven patterns. Without it or `unread_exclude`, an unread
    /// `root` counts as the config's own folder, which holds for a plain config object only.
    pub(in crate::integration_tests::test_config) proven_only: bool,
}

impl Options {
    /// Whether tests can belong to this config although its patterns miss them.
    pub(in crate::integration_tests::test_config) fn misses_tests(&self) -> bool {
        self.include_gap.unread || self.unread_root
    }

    /// Whether an unread spread can set `root`, or replace the one that was read.
    pub(in crate::integration_tests::test_config) fn can_hide_root(&self) -> bool {
        self.moved_root || (self.hidden_root && (self.root.is_none() || self.replaced_fields))
    }

    /// Whether the unread `root` of the config around it can move this project. Vitest
    /// resolves the `root` of an inline project against it, so only an absolute one stays.
    pub(super) fn moves_with_config(&self) -> bool {
        !self.root.as_ref().is_some_and(|root| root.is_absolute())
    }

    /// Whether a project of this config takes over a field that was not read.
    pub(in crate::integration_tests::test_config) fn passes_unread_to(
        &self,
        project: &Self,
    ) -> bool {
        !project.standalone_config
            && ((self.include_gap.unread && project.include.is_none())
                || ((self.unread_root || self.can_hide_root()) && project.moves_with_config())
                || self.unread_exclude)
    }

    /// Drops the `exclude` patterns of the names that change in this module. An `include`
    /// that uses one keeps its patterns, but it can match more tests.
    pub(in crate::integration_tests::test_config) fn settle_lists(
        &mut self,
        module: &Path,
        is_outdated: impl Fn(&ListSource) -> bool,
    ) {
        let is_stale = |source: &ListSource| source.module == module && is_outdated(source);
        for list in &mut self.suites.in_source {
            list.incomplete |= is_stale(&list.source);
        }
        if self.test_alias_sources.iter().any(is_stale) {
            self.test_aliases = RuntimeAliases::Unknown;
        }
        if self.alias_sources.iter().any(is_stale) {
            self.aliases = RuntimeAliases::Unknown;
        }
        let includes = self.include_sources.iter();
        for source in includes.filter(|source| is_stale(source)) {
            self.include_gap.unread = true;
            // The new field can also be `projects`, which replaces the config's own patterns.
            self.incomplete_projects |= source.bare;
        }
        self.exclude_sources.retain(|source| {
            let changed = is_stale(source);
            if changed {
                self.unread_exclude = true;
                if let Some(exclude) = &mut self.exclude {
                    exclude.retain(|pattern| !source.patterns.contains(pattern));
                }
            }
            !changed
        });
    }

    /// The other modules whose objects gave this config its lists.
    pub(in crate::integration_tests::test_config) fn imported_list_modules(
        &self,
        module: &Path,
    ) -> BTreeSet<PathBuf> {
        let sources = self
            .include_sources
            .iter()
            .chain(self.suites.in_source.iter().map(|list| &list.source))
            .chain(&self.exclude_sources)
            .chain(&self.test_alias_sources)
            .chain(&self.alias_sources);
        let modules = sources.map(|source| source.module.clone());
        modules.filter(|imported| imported != module).collect()
    }

    /// Patterns of tests that can belong to this config although it was not fully
    /// read: the runner's defaults, and every pattern below a `root` that is a guess or
    /// next to an `exclude` that was not read.
    pub(super) fn unproven_include(&self) -> Vec<String> {
        let read = self.include.as_deref().unwrap_or_default();
        let mut patterns = Vec::new();
        if self.unread_root || self.unread_exclude {
            patterns.extend_from_slice(read);
        }
        if self.misses_tests() || (self.unread_exclude && self.include.is_none()) {
            let defaults = default_include().into_iter();
            patterns.extend(defaults.filter(|pattern| !read.contains(pattern)));
        }
        patterns
    }
}

/// The names of a module that give one list its patterns.
#[derive(Clone)]
pub(in crate::integration_tests::test_config) struct ListSource {
    pub(in crate::integration_tests::test_config) module: PathBuf,
    pub(in crate::integration_tests::test_config) names: BTreeSet<String>,
    pub(in crate::integration_tests::test_config) patterns: Vec<String>,
    /// The names hold an object without `include`, and only a new field can add one.
    pub(in crate::integration_tests::test_config) bare: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) enum Extends {
    False,
    True,
    Config(String),
    Unknown {
        path: PathBuf,
        span: Option<(u32, u32)>,
    },
}
include!("options/aliases.rs");
