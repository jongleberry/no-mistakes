pub(crate) use no_mistakes_rule_kernel::check_ratchet::fingerprint;
pub use no_mistakes_rule_kernel::check_ratchet::{
    BaselineCounts, BaselineDocument, BaselineEntry, BaselineGrowth, BaselineReport, BaselineSite,
    BaselineWriteMode,
};

#[doc(hidden)]
pub mod advisories;
mod coverage;
pub use coverage::BaselineCoverage;
pub(crate) use coverage::{annotation_head_profile_id, profile_id};
#[doc(hidden)]
pub use coverage::{
    build_legacy_ownerless_graph, prepare_legacy_ownerless_plan, LegacyOwnerlessGraphInputs,
};
mod io;
pub use io::BaselineRun;

const REQUIRED_PREDICATE_OWNER_PROFILE: &str = "required-predicate-owner:";
const SQL_ADVISORY_OWNER_PROFILE: &str = "sql-advisory-owner:";
pub(crate) const NATIVE_FULL_PROFILE: &str = "native-full";

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod coverage_tests;
