pub mod ast;
mod messages;
pub mod native;
pub mod options;
pub use no_mistakes_testing_engine::test_reliability::{
    playwright_provenance, ExportedProjectList, ExportedProjectLists, ImportedLocation, Location,
    Origin, Position, SettingsImport, Shape, SourceDemand,
};
pub mod workflow;

pub use messages::{finding_details, unresolved_binding_message};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{
    compile_fixtures, validate_playwright_no_serial, validate_test_commands,
    validate_test_no_retries, AllowEntry, Allowlist, FixtureExportEntry, RetryOptions,
    SerialOptions,
};

pub const RULE_ID: &str = "test-no-retries";
pub use RULE_ID as TEST_NO_RETRIES;
pub const PLAYWRIGHT_NO_SERIAL: &str = "playwright-no-serial";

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
