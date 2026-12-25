//! Which diagnostics each command prints, and how.

use crate::types::{Diagnostic, DiagnosticKind};

impl Diagnostic {
    pub fn is_standalone_policy(&self) -> bool {
        self.kind == DiagnosticKind::PolicyAbstention
    }

    /// Kept by aggregate `check` when no producer or worker globs are set:
    /// everything that a policy with its own `queues` key says.
    pub fn needs_no_globs(&self) -> bool {
        self.is_standalone_policy() || self.kind == DiagnosticKind::PolicyNote
    }
}

pub fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    format!(
        "{}: {}:{} {}",
        diagnostic.severity, diagnostic.file, diagnostic.line, diagnostic.message
    )
}

pub fn is_check_warning(diagnostic: &Diagnostic) -> bool {
    diagnostic.is_standalone_policy()
        || matches!(
            diagnostic.kind,
            DiagnosticKind::WorkerRateLimitUnresolved | DiagnosticKind::CheckAbstention
        )
}

/// Aggregate `check` cannot list diagnostics, so it also warns about the calls
/// that `queues check` names only with `--include-diagnostics`.
pub fn is_aggregate_warning(diagnostic: &Diagnostic) -> bool {
    is_check_warning(diagnostic) || diagnostic.kind == DiagnosticKind::PolicyNote
}

pub fn format_aggregate_warning(diagnostic: &Diagnostic) -> String {
    format!(
        "queues-check: {}:{} {}",
        diagnostic.file, diagnostic.line, diagnostic.message
    )
}
