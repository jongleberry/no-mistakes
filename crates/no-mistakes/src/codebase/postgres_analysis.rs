use crate::codebase::check_facts::CheckFactPlan;
use std::sync::OnceLock;

pub mod executor_warning_scan;
mod fallback;
mod fallback_fns;
mod fallback_fns_ops;
mod hooks;
pub mod identifier_plan;
pub use no_mistakes_postgres_engine::options;
pub mod scans;
mod types;
pub use no_mistakes_postgres_engine::verdict;

pub use hooks::Hooks;
pub use types::{
    BaselineSqlEvidence, CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest,
    DirectiveSqlSite, EmbeddedSqlParseFailure, FileInput, FilePayload, LiteralSupport, MapPayload,
    RatchetSqlSite, RecoveryPath, SqlAdvisoryKey, SqlAdvisoryOwner, SqlGapSink, SqlGapSite,
    SqlGapSites, UnprovenMemberQuerySite,
};

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

pub fn hooks() -> &'static Hooks {
    HOOKS.get().copied().unwrap_or(&fallback::CORE_FALLBACK)
}
