use crate::tests::Warning;
use serde::Serialize;

/// The elapsed time for one `impacted-checks` analysis phase.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImpactedChecksTiming {
    /// Stable phase identifier.
    pub phase: String,
    /// Fractional milliseconds elapsed in the phase.
    pub duration_ms: f64,
}

/// A single validation command to run.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CheckCommand {
    /// Runner or configured check name (e.g. `vitest`, `eslint`).
    pub name: String,
    /// What kind of check this is.
    pub kind: CheckKind,
    /// Full command argv.
    pub command: Vec<String>,
    /// Changed files that triggered this command.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// Why an impacted-checks report contains no checks.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImpactedChecksEmptyResult {
    /// Stable machine-readable reason code.
    pub code: String,
    /// Human-readable explanation of the empty result.
    pub message: String,
}

/// The category of a [`CheckCommand`].
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckKind {
    /// A test command derived from the test-plan engine.
    Test,
    /// A configured generic check (lint, typecheck, …).
    Generic,
}

/// The result of an impacted-checks query.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImpactedChecksReport {
    /// The changed files considered (repo-relative, slash-normalized).
    pub changed_files: Vec<String>,
    /// Validation commands to run, deduped and sorted.
    pub checks: Vec<CheckCommand>,
    /// Warnings propagated from the test-plan engine.
    pub warnings: Vec<Warning>,
    /// True when test selection triggered a scoped or full-suite fallback.
    pub fallback_triggered: bool,
    /// Present only when the successful report has no changed files or checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty_result: Option<ImpactedChecksEmptyResult>,
}
