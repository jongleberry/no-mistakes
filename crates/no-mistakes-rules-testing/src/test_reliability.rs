pub mod ast;
mod messages;
pub mod native;
pub mod options;
pub mod playwright_provenance;
pub mod workflow;

pub use messages::{finding_details, unresolved_binding_message};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{
    compile_fixtures, validate_playwright_no_serial, validate_test_commands,
    validate_test_no_retries, AllowEntry, Allowlist, FixtureExportEntry, RetryOptions,
    SerialOptions,
};
use std::{path::PathBuf, sync::Arc};

pub const RULE_ID: &str = "test-no-retries";
pub use RULE_ID as TEST_NO_RETRIES;
pub const PLAYWRIGHT_NO_SERIAL: &str = "playwright-no-serial";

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
    /// The export of a factory module that `Shape::ReadFactory` stands for.
    pub factory: Option<Arc<str>>,
    /// Entries resolved from an imported repository `const` project list.
    pub resolved_projects: Option<Vec<ImportedLocation>>,
}

#[derive(Clone)]
pub struct ImportedLocation {
    pub file: PathBuf,
    pub location: Location,
}

#[derive(Default)]
pub struct ExportedProjectLists {
    pub lists: rustc_hash::FxHashMap<String, ExportedProjectList>,
    pub aliases: rustc_hash::FxHashMap<String, playwright_provenance::ImportRef>,
    pub changed_imports: Vec<playwright_provenance::ImportRef>,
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
    /// What it reads from the export: `test` for `base.test`.
    pub members: Vec<String>,
    /// The module, once the request's import resolver has found it.
    pub module: Option<PathBuf>,
}

#[derive(Clone, Copy)]
pub enum Shape {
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
    /// A factory function whose configurations are all read.
    ReadFactory,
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

pub fn findings_for<'a>(
    file: &str,
    id: &str,
    max_retries: u64,
    allowlist: &Allowlist,
    locations: impl Iterator<Item = &'a Location>,
) -> Vec<RuleFinding> {
    locations
        .filter_map(|location| {
            if location
                .project
                .as_ref()
                .is_some_and(|project| allowlist.projects.contains(project))
            {
                return None;
            }
            let (target, message) = finding_details(location, id, max_retries)?;
            Some(RuleFinding {
                rule: id.into(),
                file: file.into(),
                line: location.line,
                message,
                import: None,
                target: Some(target.into()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            })
        })
        .collect()
}
