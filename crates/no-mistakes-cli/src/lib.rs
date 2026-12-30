//! The published library links the core engine with all rule implementations.

pub use no_mistakes_core::*;
pub use no_mistakes_register_postgres::postgres_idempotent_insert;
pub use no_mistakes_test_plan::audit::{
    audit_test_selection, TestAuditExecutionEvidence, TestAuditObservation,
    TestAuditObservationsArtifact, TestAuditPlanArtifact, TestAuditProvenance, TestAuditReport,
    TestAuditSelectionEvidence, TestAuditSymbol,
};
pub use no_mistakes_test_plan::impacted_checks;
pub use no_mistakes_test_plan::impacted_checks::{run as impacted_checks_run, ImpactedChecksArgs};

#[doc(hidden)]
pub mod tests {
    pub use no_mistakes_core::tests::*;
    pub use no_mistakes_test_plan::{audit, comment, graph, targets, why};
}

pub mod dynamodb_api {
    pub use no_mistakes_register_ops::dynamodb::api::{
        budgets, DynamodbAnalyzeOptions, DynamodbAnalyzeReport, DynamodbBudgetsApiOptions,
    };

    pub fn analyze(options: &DynamodbAnalyzeOptions) -> anyhow::Result<DynamodbAnalyzeReport> {
        no_mistakes_register_ops::dynamodb::api::analyze(options)
    }
}

#[cfg(feature = "mermaid-validation")]
pub mod mermaid_validation {
    pub use no_mistakes_rules_quality::mermaid_validation::{
        validate_markdown, MermaidValidationDiagnostic, MermaidValidationDiagnosticCode,
        MermaidValidationResult,
    };
}

mod registration;

fn install_registered_rules() {
    no_mistakes_core::codebase::rules::rule_set::install(registration::rules());
    no_mistakes_core::tests::hooks::install(&no_mistakes_test_plan::CLI_HOOKS);
}

ctor::declarative::ctor! {
    // SAFETY: Only publish an immutable static. No allocation, I/O or worker startup.
    #[ctor(unsafe)]
    fn install_rules() {
        install_registered_rules();
    }
}
