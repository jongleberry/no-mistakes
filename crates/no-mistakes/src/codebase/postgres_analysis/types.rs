use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use crate::config::v2::{
    schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef},
    NoMistakesConfig,
};
use no_mistakes_postgres_engine::EmbeddedSqlSourcePosition;
use no_mistakes_rule_kernel::finding::RuleFinding;
use oxc_ast::ast::Program;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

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

pub struct LiteralSupport<'a> {
    pub facts: FileIdMap<crate::codebase::check_facts::CheckFileFacts>,
    pub load: &'a dyn Fn(&Path) -> Option<crate::codebase::check_facts::CheckFileFacts>,
}

#[derive(Debug, serde::Serialize)]
pub struct UnprovenMemberQuerySite {
    pub file: String,
    pub line: u32,
    pub receiver: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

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
    pub analysis_profiles: BTreeSet<String>,
}

#[doc(hidden)]
pub type SqlGapSites = BTreeMap<(u32, u32), SqlGapSite>;

#[derive(Clone)]
#[doc(hidden)]
pub struct SqlGapSite {
    pub line: usize,
    pub prefixes: BTreeSet<String>,
    pub analysis_profiles: BTreeSet<String>,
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

#[doc(hidden)]
pub type SqlAdvisoryKey = (
    super::options::EmbeddedSqlOptions,
    String,
    String,
    (u32, u32),
    String,
    u8,
    Vec<String>,
);
type DisplayFindingKey = (String, String, usize, String);
type MergedFindingOwners = crate::fx::FxHashSet<(PathBuf, usize)>;
type NativeStatementDigests = BTreeMap<(u64, u64), (String, String)>;
type ConsumedDirectives =
    BTreeSet<crate::codebase::rules::disable_directive_audit::ConsumedDisableDirective>;

pub type SqlAdvisoryOwner = (PathBuf, (u32, u32), Option<u32>);
type AdvisoryOwners = BTreeSet<(SqlAdvisoryOwner, String, Option<String>)>;

#[derive(Default)]
#[doc(hidden)]
pub struct BaselineSqlEvidence {
    #[doc(hidden)]
    pub deferred_shapes: dashmap::DashSet<String>,
    #[doc(hidden)]
    pub consumed: std::sync::Mutex<ConsumedDirectives>,
    #[doc(hidden)]
    pub gaps: dashmap::DashMap<PathBuf, SqlGapSites>,
    #[doc(hidden)]
    pub offsets: dashmap::DashMap<(String, usize, String), BTreeSet<String>>,
    #[doc(hidden)]
    pub advisory_owners: dashmap::DashMap<SqlAdvisoryKey, AdvisoryOwners>,
    #[doc(hidden)]
    pub native_findings: dashmap::DashMap<DisplayFindingKey, NativeStatementDigests>,
    #[doc(hidden)]
    pub merged_finding_owners: dashmap::DashMap<DisplayFindingKey, MergedFindingOwners>,
}

#[doc(hidden)]
pub type SqlGapSink = Arc<BaselineSqlEvidence>;

#[derive(Clone)]
pub struct EmbeddedSqlParseFailure {
    pub application: Arc<RuleDef>,
    pub path: PathBuf,
    pub message: String,
}

#[derive(Default)]
pub struct CatalogCheckRequest<'a> {
    pub connection_env: Option<&'a str>,
    pub conflicts: Option<CatalogConflicts>,
    pub treatment: Option<CatalogConflictTreatment>,
}

pub struct CatalogCheckInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub facts: &'a CheckFactMap,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub request: CatalogCheckRequest<'a>,
}

pub struct CatalogCheckProjection {
    pub config: NoMistakesConfig,
    pub facts: CheckFactMap,
    pub alternate: Option<(NoMistakesConfig, CheckFactMap)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub unresolved: Vec<RuleFinding>,
}

impl CatalogCheckProjection {
    pub fn merge_alternate_findings(
        primary: &mut Vec<RuleFinding>,
        mut alternate: Vec<RuleFinding>,
        config: &NoMistakesConfig,
    ) {
        let observed: BTreeSet<_> = alternate.iter().collect();
        let shared: BTreeSet<_> = primary
            .iter()
            .filter(|finding| observed.contains(finding))
            .cloned()
            .collect();
        alternate.retain(|finding| !shared.contains(finding));
        for finding in primary.iter_mut() {
            if config.rule_configured(&finding.rule) && !shared.contains(finding) {
                finding.message.insert_str(0, "[sql] ");
            }
        }
        for finding in &mut alternate {
            finding.message.insert_str(0, "[database] ");
        }
        primary.extend(alternate);
    }
}

#[doc(hidden)]
pub struct DirectiveSqlSite {
    pub sql: String,
    pub positions: Vec<EmbeddedSqlSourcePosition>,
    pub base: u32,
}
