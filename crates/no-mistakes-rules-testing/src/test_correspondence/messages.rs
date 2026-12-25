use super::baseline_audit;
use no_mistakes_rule_kernel::file_diagnostics::{
    route_application, AnalysisDiagnostics, Unanalyzable,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

pub const INLINE_SUBJECT: &str = "inline test module must use its parent module";
pub const TEST_SUBJECT: &str = "test must use its corresponding source module";
pub const FOREIGN_SUBJECT: &str = "test subject lives in another package; move the test to ";
pub const SUBJECT_PARSE_FAILURE: &str = "could not analyze test subject: ";
pub const TEST_LOCATION: &str = "test has no corresponding source in its expected location";
pub const SOURCE_LOCATION: &str = "source has no corresponding test";
/// Follows [`SOURCE_LOCATION`]. A legacy baseline row holds the message without it.
pub const SOURCE_LOCATION_FIX: &str = "; add one";
pub const MANIFEST_PARSE_FAILURE: &str = "could not parse Cargo.toml, so its crate is not checked";
pub const SOURCE_PARSE_FAILURE: &str = "could not parse Rust test correspondence source";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    InlineSubject,
    TestSubject,
    ForeignSubject,
    SubjectParseFailure,
    TestLocation,
    SourceLocation,
    ManifestParseFailure,
    SourceParseFailure,
}

impl FindingKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InlineSubject => "inline-subject",
            Self::TestSubject => "test-subject",
            Self::ForeignSubject => "foreign-subject",
            Self::SubjectParseFailure => "subject-parse-failure",
            Self::TestLocation => "test-location",
            Self::SourceLocation => "source-location",
            Self::ManifestParseFailure => "manifest-parse-failure",
            Self::SourceParseFailure => "source-parse-failure",
        }
    }

    pub const fn coverage_bit(self) -> u8 {
        match self {
            Self::InlineSubject
            | Self::TestSubject
            | Self::ForeignSubject
            | Self::SubjectParseFailure => baseline_audit::SUBJECT,
            Self::TestLocation => baseline_audit::TEST_LOCATION,
            Self::SourceLocation => baseline_audit::SOURCE_LOCATION,
            Self::ManifestParseFailure => baseline_audit::MANIFEST,
            Self::SourceParseFailure => baseline_audit::EXISTING_SOURCE,
        }
    }
}

pub struct ClassifiedFinding {
    pub kind: FindingKind,
    pub finding: RuleFinding,
}

#[derive(Default)]
pub struct RoutedFindings {
    pub findings: Vec<ClassifiedFinding>,
    pub advisories: Vec<ClassifiedFinding>,
}

impl RoutedFindings {
    pub fn into_diagnostics(self) -> AnalysisDiagnostics {
        AnalysisDiagnostics {
            findings: self
                .findings
                .into_iter()
                .map(|entry| entry.finding)
                .collect(),
            advisories: self
                .advisories
                .into_iter()
                .map(|entry| entry.finding)
                .collect(),
            suppressed: Vec::new(),
        }
    }
}

pub fn route_classified_with_policy(
    policy: Unanalyzable,
    message: Option<&str>,
    raw: Vec<ClassifiedFinding>,
) -> RoutedFindings {
    let mut routed = RoutedFindings::default();
    for entry in raw {
        let kind = entry.kind;
        let mut diagnostics = route_application(policy, message, vec![entry.finding], |_| true);
        routed.findings.extend(
            diagnostics
                .findings
                .drain(..)
                .map(|finding| ClassifiedFinding { kind, finding }),
        );
        routed.advisories.extend(
            diagnostics
                .advisories
                .drain(..)
                .map(|finding| ClassifiedFinding { kind, finding }),
        );
    }
    routed
}
