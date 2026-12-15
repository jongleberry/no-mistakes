pub mod annotation;
pub mod scan;
pub const RULE_ID: &str = "postgres-lock-written-rows-only";
pub const SHARE_LOCK_THEN_WRITE: &str = "share-lock-then-write";
pub const REDUNDANT_PRELOCK: &str = "redundant-prelock";
const REDUNDANT_SUBQUERY: &str = "redundant-subquery-lock";
const PRIOR_VALUE: &str = "prelock-to-read-prior-value";
const GUARD_EXISTS: &str = "guard-exists-lock";
pub const TRIGGER_LOCK: &str = "row-lock-in-trigger-function";
pub use self::annotation::ANNOTATION_CLAIMS_LOCK;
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
