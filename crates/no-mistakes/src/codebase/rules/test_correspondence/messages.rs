use super::baseline_audit;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

pub(super) const INLINE_SUBJECT: &str = "inline test module must use its parent module";
pub(super) const TEST_SUBJECT: &str = "test must use its corresponding source module";
pub(super) const FOREIGN_SUBJECT: &str = "test subject lives in another package; move the test to ";
pub(super) const SUBJECT_PARSE_FAILURE: &str = "could not analyze test subject: ";
pub(super) const TEST_LOCATION: &str = "test has no corresponding source in its expected location";
pub(super) const SOURCE_LOCATION: &str = "source has no corresponding test";
pub(super) const MANIFEST_PARSE_FAILURE: &str =
    "could not parse Cargo.toml, so its crate is not checked";
pub(super) const SOURCE_PARSE_FAILURE: &str = "could not parse Rust test correspondence source";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum FindingKind {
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
    pub(super) const fn as_str(self) -> &'static str {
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

    pub(super) const fn coverage_bit(self) -> u8 {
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

pub(super) struct ClassifiedFinding {
    pub(super) kind: FindingKind,
    pub(super) finding: RuleFinding,
}

#[derive(Default)]
pub(super) struct RoutedFindings {
    pub(super) findings: Vec<ClassifiedFinding>,
    pub(super) advisories: Vec<ClassifiedFinding>,
}

impl RoutedFindings {
    pub(super) fn into_diagnostics(self) -> AnalysisDiagnostics {
        AnalysisDiagnostics {
            findings: self.findings.into_iter().map(|entry| entry.finding).collect(),
            advisories: self.advisories.into_iter().map(|entry| entry.finding).collect(),
            suppressed: Vec::new(),
        }
    }
}

pub(super) fn route_classified(
    config: &NoMistakesConfig,
    rule: &RuleDef,
    raw: Vec<ClassifiedFinding>,
) -> Result<RoutedFindings> {
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let message = rule.message.as_deref();
    let mut routed = RoutedFindings::default();
    for mut entry in raw {
        if let Some(custom) = message {
            entry.finding.message = custom.to_owned();
        }
        if entry.finding.target.as_deref() == Some("unanalyzable") {
            match policy {
                Unanalyzable::Report | Unanalyzable::Error => routed.findings.push(entry),
                Unanalyzable::Advise => routed.advisories.push(entry),
                Unanalyzable::Ignore => {}
            }
        } else {
            routed.findings.push(entry);
        }
    }
    Ok(routed)
}
