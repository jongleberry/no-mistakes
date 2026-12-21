mod postgres_catalog;
pub use super::test_plan::{
    JsonKeyJoin, NamedFullSuiteTrigger, TestPlanConfig, TestPlanDependencies, TestPlanEnvironment,
    TestPlanFrameworkConfig, TestPlanGroup, TestPlanGroupType,
    TestPlanIgnoredChangedTestsFramework, TestPlanJsonAsset, TestPlanLimit, TestPlanPercent,
    TestPlanProjectDependency, TestPlanTargetedProjectDependency, UnresolvedTestConfig,
};
pub use crate::changes::config::{ChangeCategory, ChangeRule, ChangesConfig, IdRule, KeysOf};
pub use postgres_catalog::{
    CatalogConflictAllowance, CatalogConflictTreatment, CatalogConflicts,
    PostgresCatalogCheckConfig,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod applications;
pub use no_mistakes_postgres_rules::column_check_constraints::{
    PostgresColumnCheckAllowEntry, PostgresColumnCheckConstraintsOptions,
    PostgresColumnCheckPredicate, PostgresColumnCheckRequirement,
};
mod effects;
mod infra_config;
pub mod loaded_path;
mod provenance;
pub use provenance::ConfigProvenance;
mod project_postgres;
mod react_traits;
pub use react_traits::ReactTraitsConfig;
mod rule_targets;
mod tests_config;
pub use effects::{EffectKindConfig, EffectReturnedMemberConfig, EffectTargetConfig};
pub use infra_config::{InfraConfig, TerraformConfig, TerraformTestConvention};
pub use no_mistakes_rule_kernel::config::ci_checks::{
    CheckCommandDef, CheckFileArgs, ChecksConfig, CiConfig, NxTaskInputRef, TaskInputRef,
    TurboTaskInputRef,
};
pub use no_mistakes_rule_kernel::config::queues::{
    EnqueueFactory, EnqueuePropertySelector, EnqueueSelector, JobRetentionKey, JobSchedulerFactory,
    JobStateAsRecordConfig, ProjectWaitScopes, QueueConfig, QueueFactoryRoles,
    QueueIncludeTestsConfig, QueueNameFactory, QueueWaitPatterns, QueuesTopLevelConfig,
    UnboundedJobRetentionConfig, WorkerFactory,
};
pub(crate) use no_mistakes_rule_kernel::config::rules::{
    invalid_option, postgres_executors, unused_allow_policies,
};
pub use no_mistakes_rule_kernel::config::rules::{
    DisableDirectivePolicy, PostgresPolymorphicTargetAllowEntry, PostgresPolymorphicTargetOptions,
    RuleDef, RuleScope, RuleSeverity, RuleTestTargets, StringOrList,
};
pub use no_mistakes_rule_kernel::validate_options::OptionLocation;
pub use project_postgres::{
    ProjectPostgresConfig, ProjectPostgresExecutors, ProjectPostgresTrustedSqlTag,
};
pub use tests_config::{
    CargoTestRunner, DartConfig, DotnetConfig, DotnetProjectConfig, ElixirConfig, GoBuild,
    GoConfig, HttpClientHelper, ImpactConfig, JavaConfig, JestConfig, KotlinConfig, NodeConfig,
    PhpConfig, PlaywrightAppBinding, PlaywrightCoverageConfig, PlaywrightSelectorWrapper,
    PlaywrightSelectors, PlaywrightTestConfig, PythonConfig, RailsConfig, RouteCoverageFramework,
    RouteCoverageHelper, RouteCoverageSource, RustLangConfig, StorybookConfig, SwiftConfig,
    TestProjectPolicy, Tests, VitestConfig,
};

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct NoMistakesConfig {
    #[doc(hidden)]
    #[serde(rename = "version", skip_serializing)]
    pub legacy_version: serde::de::IgnoredAny,
    #[doc(hidden)]
    #[serde(rename = "ignoreRoutes", skip_serializing)]
    pub legacy_ignore_routes: serde::de::IgnoredAny,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub value_flow_exclude: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<super::Effort>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unanalyzable: Option<super::Unanalyzable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unanalyzable_sql: Option<super::Unanalyzable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline_ratchet: Option<String>,
    /// Policy for stale, unknown, or disabled suppression directives.
    pub report_unused_disable_directives: DisableDirectivePolicy,
    /// Policy for unused exceptions, including absent literal file selectors.
    pub report_unused_allow_entries: DisableDirectivePolicy,
    #[doc(hidden)]
    #[serde(skip)]
    pub missing_allow_audit_scope_incomplete: bool,
    #[serde(skip)]
    pub effort_override: Option<super::Effort>,
    /// `check --base` ref for shrink-only allow lists. Not configuration.
    #[serde(skip)]
    pub allow_shrink_base: Option<String>,
    /// Set when `check --config <file>` selected the config: only that file loads, so
    /// shrink-only comparison reads only that file at the merge base. Not configuration.
    #[serde(skip)]
    pub allow_shrink_explicit_config: bool,
    /// Set on the check path so allow-list comparison runs after `--base` is known.
    #[serde(skip)]
    pub allow_shrink_check: bool,
    #[serde(skip)]
    pub analysis_warnings: Vec<String>,
    #[serde(skip)]
    pub analysis_fallbacks: Vec<super::AnalysisFallback>,
    #[serde(skip)]
    pub only_rules_selected: bool,
    /// Standalone inventory uses the enabled applications before check selectors.
    #[serde(skip)]
    pub postgres_lock_inventory_configured_once: bool,
    #[serde(skip)]
    pub skipped_rules: Vec<crate::codebase::rules::rule_selectors::SkippedRule>,
    /// Legacy React analyzer root retained for compatibility with the
    /// standalone `react` commands and the aggregate `check` command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frontend_root: Option<String>,
    /// Legacy top-level React no-fetch assertion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assert_no_fetch: Option<bool>,
    /// Legacy nested React analyzer settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub react_traits: Option<ReactTraitsConfig>,
    pub filesystem: FilesystemConfig,
    pub infra: InfraConfig,
    pub projects: BTreeMap<String, Project>,
    pub queues: QueuesTopLevelConfig,
    /// Named effect families for the `effects` query, keyed by `<kind>`.
    pub effects: BTreeMap<String, EffectKindConfig>,
    pub tests: Tests,
    #[serde(rename = "testPlan", alias = "test_plan")]
    pub test_plan: TestPlanConfig,
    pub rules: Vec<RuleDef>,
    /// Set after PostgreSQL project scope inheritance. Not configuration.
    #[serde(skip, default)]
    pub postgres_project_scope_materialized: bool,
    #[serde(skip_serializing_if = "PostgresCatalogCheckConfig::is_default")]
    pub postgres_catalog: PostgresCatalogCheckConfig,
    /// Config file the loader read. Not part of the declared configuration.
    #[serde(skip, default)]
    pub loaded_config_path: loaded_path::LoadedConfigPath,
    #[serde(skip, default)]
    pub config_provenance: ConfigProvenance,
    #[doc(hidden)]
    #[serde(skip, default)]
    pub unused_allow_policies: unused_allow_policies::UnusedAllowPolicies,
    /// GitHub Actions workflow analysis configuration (`no-mistakes ci`).
    pub ci: CiConfig,
    /// Changed-file validation command mappings (`no-mistakes impacted-checks`).
    pub checks: ChecksConfig,
    #[serde(skip_serializing_if = "ChangesConfig::is_empty")]
    pub changes: ChangesConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FilesystemConfig {
    pub skip_directories: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Project {
    #[serde(rename = "type")]
    pub type_: Option<ProjectType>,
    pub root: Option<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub routes: Vec<String>,
    pub queues: QueueConfig,
    pub trpc: TrpcConfig,
    pub rewrites: Vec<RewriteRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postgres: Option<ProjectPostgresConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RewriteRule {
    pub source: String,
    pub destination: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectType {
    Server,
    Nextjs,
    Remix,
    Vitejs,
    Library,
    Tests,
    Rust,
    CloudflareWorkers,
}

include!("schema_trpc.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "schema/postgres_executors/tests.rs"]
mod postgres_executors_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "schema/queues_patterns/tests.rs"]
mod queues_patterns_tests;
