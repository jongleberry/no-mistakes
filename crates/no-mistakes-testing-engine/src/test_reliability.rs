mod factory;
pub use factory::ConfigExport;
pub mod options;
pub mod playwright_provenance;
pub mod playwright_provenance_ast;
use std::{path::PathBuf, sync::Arc};

pub fn is_native_retry_source(path: &std::path::Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == "nextest.toml"
        || name.ends_with(".nextest.toml")
        || path.extension().and_then(|e| e.to_str()) == Some("cs")
}

#[derive(Clone)]
pub struct Location {
    pub shape: Shape,
    pub line: usize,
    pub project: Option<String>,
    pub origin: Origin,
    pub playwright_candidates: Vec<playwright_provenance::ImportRef>,
    pub playwright_import: Option<playwright_provenance::ImportRef>,
    pub playwright_binding: Option<Arc<str>>,
    pub playwright_wrappers: Vec<playwright_provenance::WrapperCall>,
    pub malformed_playwright_fixture: Option<String>,
    pub resolved_playwright_exports: Vec<(String, Arc<str>)>,
    pub unresolved_reason: Option<&'static str>,
    /// The import that an unread part of a configuration comes from.
    pub settings_import: Option<SettingsImport>,
    /// Only judge this entry when a config uses this export.
    pub factory: Option<Arc<ConfigExport>>,
    /// Entries resolved from imported project lists, project objects and identity-wrapper arguments.
    pub resolved_projects: Option<Vec<ImportedLocation>>,
}

#[derive(Clone)]
pub struct ImportedLocation {
    pub file: PathBuf,
    pub location: Location,
}

#[derive(Default)]
pub struct ExportedProjectLists {
    pub projects: rustc_hash::FxHashMap<String, ExportedProjectList>,
    pub identities: rustc_hash::FxHashSet<String>,
    pub lists: rustc_hash::FxHashMap<String, ExportedProjectList>,
    pub aliases: rustc_hash::FxHashMap<String, playwright_provenance::ImportRef>,
    pub changed_imports: Vec<playwright_provenance::ImportRef>,
}

impl ExportedProjectLists {
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
            && self.projects.is_empty()
            && self.identities.is_empty()
            && self.aliases.is_empty()
            && self.changed_imports.is_empty()
    }
}

pub struct ExportedProjectList {
    pub vitest: Vec<Location>,
    pub playwright: Vec<Location>,
}

#[derive(Clone)]
pub struct SettingsImport {
    pub import: playwright_provenance::ImportRef,
    /// The configuration takes what the import returns.
    pub called: bool,
    /// Only applies if the callee is proven to return its argument unchanged.
    pub argument: Option<Vec<Location>>,
    /// A later Playwright layer may replace retries by project name.
    pub may_be_overridden: bool,
    /// What it reads from the export: `test` for `base.test`.
    pub members: Vec<String>,
    /// The module, once the request's import resolver has found it.
    pub module: Option<PathBuf>,
}

#[derive(Clone, Copy)]
pub enum Shape {
    /// A Bun registration without a per-test retry override.
    BunDefault,
    /// A Bun registration whose options may or may not set a per-test retry override.
    BunDefaultUncertain,
    /// Vitest alternatives that require the configured limit to classify.
    PartialRetry {
        target: &'static str,
        proven: u64,
        replaceable: u64,
        uncertain: Option<u64>,
        unread: bool,
    },
    Retry(&'static str, Option<u64>),
    /// A count that another value of the configuration may replace. Only one
    /// above the cap needs a finding, and which one applies is not known.
    ReplaceableRetry(&'static str, Option<u64>),
    Serial(&'static str),
    /// A serial setting that another value of the configuration may replace.
    ReplaceableSerial(&'static str),
    /// A part of the configuration that may set a count out of sight.
    UnreadRetry(&'static str, Position),
    /// A serial setting whose branch condition cannot be compared safely.
    UnreadSerial(&'static str),
    /// Marks a listed export even when it has no retry settings.
    ReadFactory,
}

impl Shape {
    /// Only the rule knows whether the readable alternative suffices to report.
    pub fn at_retry_limit(self, limit: u64) -> Self {
        match self {
            Self::PartialRetry {
                target,
                proven,
                replaceable,
                uncertain,
                unread,
            } => {
                if proven > limit {
                    Self::Retry(target, Some(proven))
                } else if replaceable > limit {
                    Self::ReplaceableRetry(target, Some(replaceable))
                } else if uncertain.is_none_or(|n| n > limit) {
                    Self::UnreadRetry(target, Position::Condition)
                } else if unread {
                    Self::Retry(target, None)
                } else {
                    Self::Retry(target, Some(proven))
                }
            }
            other => other,
        }
    }
}

/// Where an unread part stands in a configuration.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// As the whole configuration, or among its entries.
    Config,
    /// As Vitest's `test` block, or among its entries.
    Test,
    /// As a list of projects, or spread into one.
    Projects,
    /// As one project of a list.
    Project,
    /// As the argument to Playwright's `test.describe.configure()`.
    Configure,
    /// Behind a nested branch condition that cannot be compared safely.
    Condition,
}

#[derive(Clone, Copy, Default)]
pub struct SourceDemand {
    pub vitest_config: bool,
    pub playwright_config: bool,
    pub playwright_factory: bool,
    pub standard_tests: bool,
    pub playwright_tests: bool,
    pub vitest_globals: bool,
    pub retry_config: bool,
}

impl SourceDemand {
    #[doc(hidden)]
    pub fn includes_playwright_tests(self) -> bool {
        self.playwright_tests
    }

    pub fn include(&mut self, other: Self) {
        self.vitest_config |= other.vitest_config;
        self.playwright_config |= other.playwright_config;
        self.playwright_factory |= other.playwright_factory;
        self.standard_tests |= other.standard_tests;
        self.playwright_tests |= other.playwright_tests;
        self.vitest_globals |= other.vitest_globals;
        self.retry_config |= other.retry_config;
    }

    pub fn includes(self, origin: Origin) -> bool {
        match origin {
            Origin::Settings => true,
            Origin::PlaywrightFactory => self.playwright_factory,
            Origin::Standard => self.standard_tests,
            Origin::VitestGlobal => self.standard_tests && self.vitest_globals,
            Origin::Playwright => self.playwright_tests,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Origin {
    Settings,
    PlaywrightFactory,
    Standard,
    VitestGlobal,
    Playwright,
}
