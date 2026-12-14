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

/// Minimal warning interface needed for deduplication and text rendering.
pub trait WarningRecord {
    fn warning_type(&self) -> &str;
    fn file(&self) -> &str;
    fn message(&self) -> &str;
}

/// The result of an impacted-checks query.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImpactedChecksReport<W> {
    /// The changed files considered (repo-relative, slash-normalized).
    pub changed_files: Vec<String>,
    /// Validation commands to run, deduped and sorted.
    pub checks: Vec<CheckCommand>,
    /// Warnings propagated from the test-plan engine.
    pub warnings: Vec<W>,
    /// True when test selection triggered a scoped or full-suite fallback.
    pub fallback_triggered: bool,
    /// Present only when the successful report has no changed files or checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty_result: Option<ImpactedChecksEmptyResult>,
}

/// Classify a report that produced no commands.
pub fn empty_result<W>(report: &ImpactedChecksReport<W>) -> Option<ImpactedChecksEmptyResult> {
    if !report.checks.is_empty() {
        return None;
    }
    let (code, message) = if report.changed_files.is_empty() {
        ("no-changed-files", "No changed files were provided.")
    } else {
        ("no-impacted-checks", "No checks matched the changed files.")
    };
    Some(ImpactedChecksEmptyResult {
        code: code.to_string(),
        message: message.to_string(),
    })
}

/// Borrowed execution target description for command batching.
#[derive(Debug, Clone, Copy)]
pub struct TestTarget<'a> {
    pub runner: &'a str,
    pub config: Option<&'a str>,
    pub project: Option<&'a str>,
    pub base_command: &'a [String],
    pub runner_args: &'a [String],
}

/// One selected test file paired with one execution target.
#[derive(Debug, Clone, Copy)]
pub struct SelectedTestTarget<'a> {
    pub test_file: &'a str,
    pub target: TestTarget<'a>,
}
