use super::analysis_session::AnalysisSession;
use super::check_facts::{CheckFactMap, CheckFactPlan, CheckFactVariant, CheckFileFacts};
use super::ts_resolver::TsConfigCatalog;
use super::ts_source::{FileIdMap, SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::any::Any;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub mod executor_warning_scan;
pub mod identifier_plan;
pub use no_mistakes_postgres_engine::options;
pub mod scans;
pub use no_mistakes_postgres_engine::verdict;

pub type FilePayload = OnceLock<Box<dyn Any + Send + Sync>>;
pub type MapPayload = Option<Arc<dyn Any + Send + Sync>>;

#[derive(Clone, Copy)]
pub struct FileInput<'a, 'ast> {
    pub root: &'a Path,
    pub path: &'a Path,
    pub source: &'a str,
    pub program: &'a Program<'ast>,
    pub plan: &'a CheckFactPlan,
}

pub enum RecoveryPath {
    Single,
    Variants,
}

type CollectProgram = fn(
    Option<&SourceStore>,
    &CheckFactVariant<'_>,
    FileInput<'_, '_>,
    Option<Arc<str>>,
) -> CheckFileFacts;
type FileSelection = fn(&Path, &Path, &CheckFactPlan) -> bool;
pub struct LiteralSupport<'a> {
    pub facts: FileIdMap<CheckFileFacts>,
    pub load: &'a dyn Fn(&Path) -> Option<CheckFileFacts>,
}

type Project = fn(
    &AnalysisSession,
    &Path,
    &SourceStore,
    Option<&TsConfigCatalog>,
    &mut FileIdMap<CheckFileFacts>,
    LiteralSupport<'_>,
) -> u32;
type Prepare = fn(&Path, &SourceStore, &CheckFactPlan, &CheckFactMap) -> MapPayload;
#[derive(Debug, serde::Serialize)]
pub struct UnprovenMemberQuerySite {
    pub file: String,
    pub line: u32,
    pub receiver: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

type UnprovenSites = fn(&Path, &FileIdMap<Arc<CheckFileFacts>>) -> Vec<UnprovenMemberQuerySite>;
type CountUnproven = fn(&FileIdMap<Arc<CheckFileFacts>>) -> u32;

type ConfigurePlan = fn(&Path, &NoMistakesConfig, &mut CheckFactPlan) -> Result<()>;
type ConfigureScope =
    fn(&Path, &NoMistakesConfig, &VisiblePathSnapshot, &mut CheckFactPlan) -> Result<()>;

#[doc(hidden)]
pub struct RatchetSqlSite {
    pub file: String,
    pub line: usize,
    pub fingerprint: String,
    /// Fingerprints that earlier versions stored for this site.
    pub legacy_fingerprints: Vec<String>,
    pub unproven: bool,
    pub uncertain: bool,
    pub exemption: Option<String>,
    pub analysis_profiles: std::collections::BTreeSet<String>,
}

pub(crate) type SqlGapSites = std::collections::BTreeMap<(u32, u32), SqlGapSite>;

#[derive(Clone)]
pub(crate) struct SqlGapSite {
    pub line: usize,
    pub prefixes: std::collections::BTreeSet<String>,
    pub analysis_profiles: std::collections::BTreeSet<String>,
    pub exemption: Option<String>,
    pub has_unexempted_producer: bool,
}

impl SqlGapSite {
    pub fn new(line: u32) -> Self {
        Self {
            line: line.max(1) as usize,
            prefixes: Default::default(),
            analysis_profiles: Default::default(),
            exemption: None,
            has_unexempted_producer: false,
        }
    }

    pub fn take_rule_exemption(&mut self) -> Option<String> {
        self.exemption
            .take()
            .filter(|_| !self.has_unexempted_producer)
    }
}
pub(crate) type SqlAdvisoryKey = (
    crate::codebase::postgres_analysis::options::EmbeddedSqlOptions,
    String,
    String,
    (u32, u32),
    String,
    u8,
    Vec<String>,
);
type DisplayFindingKey = (String, String, usize, String);
type MergedFindingOwners = crate::fx::FxHashSet<(std::path::PathBuf, usize)>;
type NativeStatementDigests = std::collections::BTreeMap<(u64, u64), (String, String)>;
type ConsumedDirectives = std::collections::BTreeSet<
    crate::codebase::rules::disable_directive_audit::ConsumedDisableDirective,
>;

pub type SqlAdvisoryOwner = (std::path::PathBuf, (u32, u32), Option<u32>);
type AdvisoryOwners = std::collections::BTreeSet<(SqlAdvisoryOwner, String, Option<String>)>;

#[derive(Default)]
#[doc(hidden)]
pub struct BaselineSqlEvidence {
    #[doc(hidden)]
    pub deferred_shapes: dashmap::DashSet<String>,
    #[doc(hidden)]
    pub consumed: std::sync::Mutex<ConsumedDirectives>,
    pub(crate) gaps: dashmap::DashMap<std::path::PathBuf, SqlGapSites>,
    pub(crate) offsets:
        dashmap::DashMap<(String, usize, String), std::collections::BTreeSet<String>>,
    pub(crate) advisory_owners: dashmap::DashMap<SqlAdvisoryKey, AdvisoryOwners>,
    pub(crate) native_findings: dashmap::DashMap<DisplayFindingKey, NativeStatementDigests>,
    pub(crate) merged_finding_owners: dashmap::DashMap<DisplayFindingKey, MergedFindingOwners>,
}
#[doc(hidden)]
pub type SqlGapSink = Arc<BaselineSqlEvidence>;
type RatchetSites = fn(&Path, &SourceStore, &CheckFactMap) -> Vec<RatchetSqlSite>;
type RatchetSqlDigest = fn(&Path, &CheckFactMap, &verdict::SqlObligationVerdict) -> Option<String>;
type RatchetSqlLineDigest = fn(&Path, &CheckFactMap, usize, Option<(u32, u32)>) -> Option<String>;

pub struct Hooks {
    pub ratchet_sites: RatchetSites,
    pub ratchet_input_failures: fn(&CheckFactMap) -> Vec<super::check_outcome::CheckFailure>,
    pub ratchet_sql_digest: RatchetSqlDigest,
    pub ratchet_sql_line_digest: RatchetSqlLineDigest,
    pub(crate) collect_program: CollectProgram,
    pub retain_source: FileSelection,
    pub recover_program: fn(FileInput<'_, '_>, RecoveryPath) -> FilePayload,
    pub failed_source: fn(&Path, &Path, &CheckFactPlan) -> FilePayload,
    pub project: Project,
    pub prepare: Prepare,
    pub count_unproven: CountUnproven,
    pub unproven_sites: UnprovenSites,
    pub needs_import_support: fn(&CheckFileFacts) -> bool,
    pub needs_importer_evidence: fn(&CheckFileFacts) -> bool,
    pub literal_import_specifiers: fn(&CheckFileFacts, bool) -> Vec<String>,
    pub configure_profiles: ConfigurePlan,
    pub configure_plan: ConfigurePlan,
    pub configure_helper_scope: ConfigureScope,
    pub has_sql_advice: fn(&NoMistakesConfig) -> bool,
}

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

pub fn hooks() -> &'static Hooks {
    HOOKS
        .get()
        .expect("Postgres analysis hooks registered by the facade")
}
