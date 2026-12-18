//! Shrink-only comparison for numeric per-entry allow lists.
//!
//! Rules share this with the baseline ratchet instead of copying the
//! raised-entry and new-entry checks. Git history is read only when a caller
//! asks for the config at a merge base.

mod applications;
mod base;
mod batch;
mod git;
mod matching;
mod options;

use std::collections::BTreeMap;

pub use applications::{applications_in, Application};
pub use base::{probe_merge_base, read_base_files, BaseFile, CONFIG_EXTENSIONS};
pub use git::read_config_at_merge_base;
pub use matching::{BaseMatch, HeadApplication, Matcher};
pub use options::enabled_rule_options;

/// Ceiling for one allow key. `None` exempts the key from the numeric cap.
pub type AllowCeiling = Option<u64>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllowShrinkViolation {
    /// The head ceiling is looser than the base ceiling for the same key.
    Raised {
        key: String,
        from: AllowCeiling,
        to: AllowCeiling,
    },
    /// The key is absent from the base and its ceiling is above `default_max`.
    /// An exemption (`to: None`) is above every finite default.
    NewAboveDefault {
        key: String,
        to: AllowCeiling,
        default_max: u64,
    },
}

/// Report allow entries that grew relative to `base`, and new entries above `default_max`.
///
/// Lowering or removing an entry is not a violation. A new ceiling at or below
/// `default_max` is not a violation. Keys are the caller's allow identity.
/// Both maps are the effective ceilings (later duplicates already collapsed).
pub fn numeric_allow_shrink_violations(
    base: &BTreeMap<String, AllowCeiling>,
    head: &BTreeMap<String, AllowCeiling>,
    default_max: u64,
) -> Vec<AllowShrinkViolation> {
    let mut violations = Vec::new();
    for (key, head_max) in head {
        match base.get(key) {
            Some(base_max) if ceiling_looser(*head_max, *base_max) => {
                violations.push(AllowShrinkViolation::Raised {
                    key: key.clone(),
                    from: *base_max,
                    to: *head_max,
                });
            }
            None if new_above_default(*head_max, default_max) => {
                violations.push(AllowShrinkViolation::NewAboveDefault {
                    key: key.clone(),
                    to: *head_max,
                    default_max,
                });
            }
            _ => {}
        }
    }
    violations
}

fn ceiling_looser(head: AllowCeiling, base: AllowCeiling) -> bool {
    match (base, head) {
        (Some(base), Some(head)) => head > base,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

fn new_above_default(head: AllowCeiling, default_max: u64) -> bool {
    match head {
        None => true,
        Some(head) => head > default_max,
    }
}

#[cfg(test)]
mod matching_tests;
#[cfg(test)]
mod tests;
