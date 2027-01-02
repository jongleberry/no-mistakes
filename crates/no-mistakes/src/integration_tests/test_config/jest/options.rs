//! The options of a Jest config or of one inline project, as they are written.

use crate::integration_tests::types::{
    DeclaredDeadlines, UnreadJestOption, UnreadJestReason, VitestSetupDependency, VitestSetupField,
};
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct JestRawOptions {
    pub(super) transforms: super::babel::Transforms,
    pub(in crate::integration_tests::test_config) display_name: Option<String>,
    pub(in crate::integration_tests::test_config) test_environment: JestOption<String>,
    pub(in crate::integration_tests::test_config) custom_export_conditions: JestOption<Vec<String>>,
    pub(in crate::integration_tests::test_config) root_dir: Option<String>,
    pub(in crate::integration_tests::test_config) roots: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_match: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_match_has_dynamic: bool,
    pub(in crate::integration_tests::test_config) test_regex_has_dynamic: bool,
    pub(super) unread_mapper_patterns: Option<Vec<String>>,
    pub(super) module_extensions: ModuleExtensions,
    /// Include the default test names alongside readable callback matchers.
    pub(super) callback_defaults: bool,
    /// Widens `unproven_include` for `tests plan` without widening `include` in `check`.
    pub(in crate::integration_tests::test_config) widen_for_plan: bool,
    /// Per-object `testMatch` lists for partly read configs, so negations stay scoped.
    pub(in crate::integration_tests::test_config) written_test_matches: Vec<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_match_lines:
        BTreeMap<String, (PathBuf, u32)>,
    pub(in crate::integration_tests::test_config) test_regex: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_path_ignore_patterns: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) setup_files: Vec<VitestSetupDependency>,
    pub(in crate::integration_tests::test_config) global_setup: Vec<VitestSetupDependency>,
    pub(in crate::integration_tests::test_config) explicit_setup_fields: BTreeSet<VitestSetupField>,
    pub(in crate::integration_tests::test_config) imported_configs: BTreeSet<PathBuf>,
    pub(in crate::integration_tests::test_config) mapper_unread: bool,
    pub(in crate::integration_tests::test_config) explicit_module_name_mapper: bool,
    pub(in crate::integration_tests::test_config) module_name_mapper: Vec<(String, Vec<String>)>,
    pub(in crate::integration_tests::test_config) require_resolve_mappers:
        BTreeMap<String, PathBuf>,
    pub(in crate::integration_tests::test_config) deadlines: DeclaredDeadlines,
    pub(in crate::integration_tests::test_config) projects: Option<Vec<JestProjectEntry>>,
    pub(in crate::integration_tests::test_config) unread: Vec<UnreadJestOption>,
    /// Whether other folders than `roots` can be searched, because it is not read.
    pub(in crate::integration_tests::test_config) roots_unread: bool,
    /// Whether options can be missing: a spread, a project or the exported object is not read,
    /// or `Object.assign` or an assigned `projects` or `roots` changes the config.
    pub(in crate::integration_tests::test_config) partly_read: bool,
    /// What the whole file says, for rules, when the config itself is only partly read.
    pub(in crate::integration_tests::test_config) written: Option<Box<JestRawOptions>>,
}

/// One project setting as written. `Inherit` means the key itself is absent;
/// `Absent` means a replacing `testEnvironmentOptions` object omitted it;
/// `Unreadable` means the key is present but static analysis cannot evaluate it.
#[derive(Clone, Debug, Default)]
pub(in crate::integration_tests::test_config) enum JestOption<T> {
    #[default]
    Inherit,
    Absent,
    Known {
        value: T,
        path: PathBuf,
        line: u32,
    },
    Unreadable {
        path: PathBuf,
        line: u32,
    },
}

impl<T> JestOption<T> {
    pub(super) fn is_inherit(&self) -> bool {
        matches!(self, Self::Inherit)
    }
}

impl JestRawOptions {
    /// Merges the matchers, setup files, imported base configs, and unread options of `other`, and takes its `rootDir` if unset. Its other options are not merged.
    pub(super) fn add(&mut self, other: JestRawOptions) {
        for (all, new) in [
            (&mut self.test_match, other.test_match),
            (&mut self.test_regex, other.test_regex),
        ] {
            if let Some(new) = new {
                all.get_or_insert_with(Vec::new).extend(new);
            }
        }
        self.test_match_has_dynamic |= other.test_match_has_dynamic;
        self.test_regex_has_dynamic |= other.test_regex_has_dynamic;
        self.widen_for_plan |= other.widen_for_plan;
        self.written_test_matches.extend(other.written_test_matches);
        for (pattern, location) in other.test_match_lines {
            self.test_match_lines.entry(pattern).or_insert(location);
        }
        self.root_dir = self.root_dir.take().or(other.root_dir);
        self.setup_files.extend(other.setup_files);
        self.global_setup.extend(other.global_setup);
        self.imported_configs.extend(other.imported_configs);
        self.unread.extend(other.unread);
    }

    /// A later value of an option replaces an earlier one that could not be read.
    pub(super) fn set_unread(&mut self, key: &'static str, at: Option<(&Path, u32)>) {
        self.set_unread_with_reason(key, at, UnreadJestReason::Unreadable);
    }

    pub(super) fn set_unread_with_reason(
        &mut self,
        key: &'static str,
        at: Option<(&Path, u32)>,
        reason: UnreadJestReason,
    ) {
        self.unread.retain(|unread| unread.key != key);
        self.unread.extend(at.map(|(path, line)| UnreadJestOption {
            key,
            path: path.to_path_buf(),
            line,
            reason,
        }));
    }
}

#[derive(Clone)]
pub(in crate::integration_tests::test_config) enum JestProjectEntry {
    Inline(Box<JestRawOptions>),
    Path(String),
    Dynamic { line: u32 },
}

impl JestProjectEntry {
    pub(super) fn is_partly_read(&self) -> bool {
        match self {
            Self::Inline(project) => project.partly_read,
            Self::Path(_) => false,
            Self::Dynamic { .. } => true,
        }
    }
}
