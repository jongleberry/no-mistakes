pub use no_mistakes_impacted_checks::{
    CheckCommand, CheckKind, ImpactedChecksEmptyResult, ImpactedChecksSkill, ImpactedChecksTiming,
    WarningRecord,
};

/// The result of an impacted-checks query.
pub type ImpactedChecksReport =
    no_mistakes_impacted_checks::ImpactedChecksReport<crate::tests::Warning>;

impl WarningRecord for crate::tests::Warning {
    fn warning_type(&self) -> &str {
        &self.r#type
    }

    fn file(&self) -> &str {
        &self.file
    }

    fn line(&self) -> Option<u32> {
        self.line
    }

    fn message(&self) -> &str {
        &self.message
    }
}
