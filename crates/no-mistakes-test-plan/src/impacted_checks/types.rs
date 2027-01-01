pub use no_mistakes_impacted_checks::{
    CheckCommand, CheckKind, ImpactedChecksEmptyResult, ImpactedChecksSkill, ImpactedChecksTiming,
};

/// The result of an impacted-checks query.
pub type ImpactedChecksReport =
    no_mistakes_impacted_checks::ImpactedChecksReport<no_mistakes_core::tests::Warning>;
