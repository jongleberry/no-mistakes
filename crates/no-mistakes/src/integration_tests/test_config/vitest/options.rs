use super::merge::default_include;
use crate::integration_tests::types::VitestSetupDependency;
use std::path::PathBuf;

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct Options {
    pub(in crate::integration_tests::test_config) concurrent: Option<bool>,
    pub(in crate::integration_tests::test_config) deadlines:
        crate::integration_tests::types::DeclaredDeadlines,
    pub(in crate::integration_tests::test_config) name: Option<String>,
    pub(in crate::integration_tests::test_config) root: Option<PathBuf>,
    pub(in crate::integration_tests::test_config) include: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) exclude: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) setup_files: Option<Vec<VitestSetupDependency>>,
    pub(in crate::integration_tests::test_config) global_setup: Option<Vec<VitestSetupDependency>>,
    /// Distinguishes an explicit empty setup list from an omitted field while
    /// config-extends provenance is being attached.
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
    /// An unread spread can hold fields that select tests.
    pub(in crate::integration_tests::test_config) hidden_fields: bool,
    /// An unread spread can replace such a field that was read before it.
    pub(in crate::integration_tests::test_config) replaced_fields: bool,
    /// `include` spreads a list that was not read, so it can match more tests.
    pub(in crate::integration_tests::test_config) unread_include: bool,
    /// `root` is not proven, so the patterns can belong to another folder.
    pub(in crate::integration_tests::test_config) unread_root: bool,
    /// Rules judge only the proven patterns. Without it, an unread `root` counts as
    /// the config's own folder, which holds for a plain config object only.
    pub(in crate::integration_tests::test_config) proven_only: bool,
}

impl Options {
    /// Whether tests can belong to this config although its patterns miss them.
    pub(in crate::integration_tests::test_config) fn misses_tests(&self) -> bool {
        self.unread_include || self.unread_root
    }

    /// Whether a project of this config takes over a field that was not read.
    pub(in crate::integration_tests::test_config) fn passes_unread_to(
        &self,
        project: &Self,
    ) -> bool {
        !project.standalone_config
            && ((self.unread_include && project.include.is_none())
                || (self.unread_root && project.root.is_none()))
    }

    /// Patterns of tests that can belong to this config although it was not fully
    /// read: the runner's defaults, and every pattern below a `root` that is a guess.
    pub(super) fn unproven_include(&self) -> Vec<String> {
        let read = self.include.as_deref().unwrap_or_default();
        let mut patterns = Vec::new();
        if self.unread_root {
            patterns.extend_from_slice(read);
        }
        if self.misses_tests() {
            let defaults = default_include().into_iter();
            patterns.extend(defaults.filter(|pattern| !read.contains(pattern)));
        }
        patterns
    }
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
