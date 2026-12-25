pub mod ast;
pub mod native;
pub mod options;
pub mod playwright_provenance;
pub mod workflow;

use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{
    compile_fixtures, validate_playwright_no_serial, validate_test_commands,
    validate_test_no_retries, AllowEntry, Allowlist, FixtureExportEntry, RetryOptions,
    SerialOptions,
};
use std::sync::Arc;

pub const RULE_ID: &str = "test-no-retries";
pub use RULE_ID as TEST_NO_RETRIES;
pub const PLAYWRIGHT_NO_SERIAL: &str = "playwright-no-serial";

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
}

#[derive(Clone, Copy, Default)]
pub struct SourceDemand {
    pub vitest_config: bool,
    pub playwright_config: bool,
    pub playwright_factory: bool,
    pub standard_tests: bool,
    pub playwright_tests: bool,
    pub vitest_globals: bool,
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

pub fn finding_details(
    location: &Location,
    id: &str,
    max_retries: u64,
) -> Option<(&'static str, String)> {
    match location.shape {
        Shape::Retry(target, count) | Shape::ReplaceableRetry(target, count)
            if id == TEST_NO_RETRIES && count.is_none_or(|count| count > max_retries) =>
        {
            let proven = count.filter(|_| matches!(location.shape, Shape::Retry(..)));
            let count = proven.map_or_else(
                || "an unverified retry count".to_string(),
                |count| format!("a retry count of {count}"),
            );
            Some((
                target,
                format!(
                    "{target} configures {count}. Keep retries at or below {max_retries} and fix the underlying test failure."
                ),
            ))
        }
        Shape::Serial(target) if id == PLAYWRIGHT_NO_SERIAL => Some((
            target,
            format!(
                "{target} limits test parallelism. Isolate test state and let Playwright run tests in parallel."
            ),
        )),
        Shape::ReplaceableSerial(target) if id == PLAYWRIGHT_NO_SERIAL => Some((
            target,
            format!(
                "{target} is unverified: a conditional config may replace it. Clear it in the last config, and let Playwright run tests in parallel."
            ),
        )),
        _ => None,
    }
}

pub fn unresolved_binding_message(relative: &str, id: &str, location: &Location) -> String {
    let binding = location.playwright_binding.as_deref().unwrap_or("test");
    if let Some(module) = &location.malformed_playwright_fixture {
        return format!(
            "{relative}:{}: cannot verify whether `{binding}` is Playwright's `test` because fixture module `{module}` could not be parsed; repair the fixture module",
            location.line
        );
    }
    if let Some((module, export)) = location
        .resolved_playwright_exports
        .first()
        .filter(|_| location.playwright_import.is_some() || location.unresolved_reason.is_none())
    {
        let reason = location
            .unresolved_reason
            .map_or_else(String::new, |reason| format!(" ({reason})"));
        return format!(
            r#"{relative}:{}: cannot verify whether imported binding `{binding}` (from `{module}` export `{export}`) is Playwright's `test`{reason}; if it is a Playwright fixture, add `{{ module: "{module}", export: "{export}" }}` to `{id}` `options.fixtures`"#,
            location.line
        );
    }
    if let Some(reason) = location.unresolved_reason {
        return format!(
            "{relative}:{}: cannot verify whether `{binding}` is Playwright's `test` ({reason}); bind it with a direct `const` chain from Playwright or suppress with `no-mistakes-disable-next-line {id}`",
            location.line
        );
    }
    let (specifier, export) = location
        .playwright_import
        .as_ref()
        .map_or(("<unknown>", "test"), |import| {
            (import.specifier.as_ref(), import.name.as_ref())
        });
    format!(
        "{relative}:{}: cannot verify whether imported binding `{binding}` (from `{specifier}` export `{export}`) is Playwright's `test`; if it is a Playwright fixture, add its repository-relative module and export to `{id}` `options.fixtures`",
        location.line
    )
}
