//! Lock check defaults shared by catalog planning and rule evaluation.
use std::collections::BTreeMap;

pub const RULE_ID: &str = "postgres-lock-written-rows-only";
pub const SHARE_LOCK_THEN_WRITE: &str = "share-lock-then-write";
pub const REDUNDANT_PRELOCK: &str = "redundant-prelock";
pub const REDUNDANT_SUBQUERY: &str = "redundant-subquery-lock";
pub const PRIOR_VALUE: &str = "prelock-to-read-prior-value";
pub const GUARD_EXISTS: &str = "guard-exists-lock";
pub const TRIGGER_LOCK: &str = "row-lock-in-trigger-function";
pub const ANNOTATION_CLAIMS_LOCK: &str = "annotation-claims-lock";
pub const CHECKS: [&str; 11] = [
    "row-lock-unwritten-relation",
    "table-lock",
    "constant-advisory-lock",
    "row-lock-outside-transaction",
    SHARE_LOCK_THEN_WRITE,
    REDUNDANT_PRELOCK,
    REDUNDANT_SUBQUERY,
    PRIOR_VALUE,
    GUARD_EXISTS,
    TRIGGER_LOCK,
    ANNOTATION_CLAIMS_LOCK,
];

pub fn is_opt_in_check(check: &str) -> bool {
    matches!(
        check,
        SHARE_LOCK_THEN_WRITE
            | REDUNDANT_PRELOCK
            | REDUNDANT_SUBQUERY
            | PRIOR_VALUE
            | GUARD_EXISTS
            | TRIGGER_LOCK
            | ANNOTATION_CLAIMS_LOCK
    )
}

use serde::Deserialize;
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Fail,
    #[default]
    Advise,
    Ignore,
}

pub fn embedded_checks_enabled(checks: &BTreeMap<String, Mode>) -> bool {
    CHECKS
        .iter()
        .any(|check| *check != TRIGGER_LOCK && check_mode(checks, check) != Mode::Ignore)
}

pub fn check_mode(checks: &BTreeMap<String, Mode>, check: &str) -> Mode {
    checks.get(check).copied().unwrap_or_else(|| {
        if is_opt_in_check(check) {
            Mode::Ignore
        } else {
            Mode::default()
        }
    })
}
