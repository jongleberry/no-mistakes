use super::{baseline, DEFAULT_BASELINE_FILE, RULE_ID};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::postgres::{
    compile_sql_include, effective_sql_include, embedded::ExecutorOption, matches_sql_include,
    EmbeddedSqlOptions, PostgresSchemaOptions, TrustedSqlTag,
};
use crate::codebase::rules::RuleGlobFilter;
use anyhow::{ensure, Result};
use globset::GlobSet;
use no_mistakes_postgres_engine::lock_inventory::{reasons, LockHelperNames};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::ops::Deref;
use std::path::Path;

#[derive(Default)]
pub(crate) struct LockScanInput {
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
    pub(crate) sql_include: Vec<String>,
    pub(crate) sql_include_locked: bool,
    pub(crate) import_specifier: String,
    pub(crate) executor_names: Vec<String>,
    pub(crate) extra_executor_names: Option<Vec<String>>,
    pub(crate) exclude_executor_names: Vec<String>,
    pub(crate) executor_factory_names: Vec<String>,
    pub(crate) executor_type_names: Vec<String>,
    pub(crate) executor_option_properties: Vec<String>,
    pub(crate) executor_options: Vec<ExecutorOption>,
    pub(crate) trusted_sql_tags: Vec<TrustedSqlTag>,
    pub(crate) helpers: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockScanTarget {
    Sql,
    TypeScript,
    /// Rust SQLx files that configuration selects but lock facts do not admit yet.
    UnadmittedRust,
}

pub(crate) struct LockScanOptions {
    pub(crate) paths: RuleGlobFilter,
    pub(crate) schema: PostgresSchemaOptions,
    pub(crate) embedded: EmbeddedSqlOptions,
    pub(crate) helpers: LockHelperNames,
}

impl LockScanOptions {
    pub(crate) fn compile(rule_id: &str, input: LockScanInput) -> Result<Self> {
        let helpers: BTreeSet<_> = input.helpers.into_iter().collect();
        ensure!(
            helpers.iter().all(|name| !name.trim().is_empty()),
            "{rule_id} helpers must be non-empty names"
        );
        let mut embedded =
            EmbeddedSqlOptions::configured(&input.import_specifier, &input.executor_names)
                .with_extra_executor_names(input.extra_executor_names.as_deref())
                .with_exclude_executor_names(&input.exclude_executor_names)
                .with_scoped_executors(&input.executor_factory_names, &input.executor_type_names)
                .with_executor_option_properties(&input.executor_option_properties)
                .with_executor_options(&input.executor_options)
                .with_trusted_sql_tags(&input.trusted_sql_tags)
                .with_exact_constant_origins();
        embedded.track_transaction_helpers = true;
        embedded.preserve_sql_receiver_identity = true;
        let schema = PostgresSchemaOptions {
            sql_include: effective_sql_include(&input.sql_include, input.sql_include_locked),
        };
        compile_sql_include(&schema.sql_include)?;
        Ok(Self {
            paths: RuleGlobFilter::new(rule_id, &input.include, &input.exclude)?,
            schema,
            embedded,
            helpers: LockHelperNames::new(helpers),
        })
    }

    pub(crate) fn has_helpers(&self) -> bool {
        !self.helpers.is_empty()
    }

    pub(crate) fn matches_helper(&self, name: &str, terminal: &str) -> bool {
        self.helpers.matches(name, terminal)
    }


    pub(crate) fn scans_executors(&self) -> bool {
        self.embedded.selects_executors() || !self.embedded.trusted_sql_tags.is_empty()
    }

    pub(crate) fn classify_file(
        &self,
        root: &Path,
        path: &Path,
        sql: &GlobSet,
    ) -> Option<LockScanTarget> {
        if path.extension().is_some_and(|ext| ext == "sql") && matches_sql_include(root, path, sql)
        {
            Some(LockScanTarget::Sql)
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && self.embedded.import_specifier == "sqlx"
            && self.scans_executors()
        {
            Some(LockScanTarget::UnadmittedRust)
        } else if is_indexable(path) && (self.has_helpers() || self.scans_executors()) {
            Some(LockScanTarget::TypeScript)
        } else {
            None
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    include: Vec<String>,
    exclude: Vec<String>,
    sql_include: Vec<String>,
    sql_include_locked: bool,
    import_specifier: String,
    executor_names: Vec<String>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    executor_factory_names: Vec<String>,
    executor_type_names: Vec<String>,
    executor_option_properties: Vec<String>,
    executor_options: Vec<ExecutorOption>,
    trusted_sql_tags: Vec<TrustedSqlTag>,
    #[serde(alias = "baseline")]
    baseline_file: Option<String>,
    baseline_unanalyzed: bool,
    helpers: Vec<String>,
    require_reason_comment: Option<String>,
    reason_comment_window: Option<usize>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    scan: LockScanOptions,
    pub(super) baseline_file: String,
    pub(super) baseline_unanalyzed: bool,
    reason_marker: Option<(String, usize)>,
}

impl Deref for CompiledOptions {
    type Target = LockScanOptions;

    fn deref(&self) -> &Self::Target {
        &self.scan
    }
}

impl CompiledOptions {
    pub(super) fn from_rule(rule: &crate::config::v2::schema::RuleDef) -> Result<Self> {
        Self::from_options(rule.try_rule_options()?)
    }

    pub(super) fn reason(&self) -> Option<(&str, usize)> {
        self.reason_marker
            .as_ref()
            .map(|(marker, window)| (marker.as_str(), *window))
    }

    pub(in crate::codebase::rules) fn from_options(opts: Options) -> Result<Self> {
        let reason_marker =
            reasons::compile(opts.require_reason_comment, opts.reason_comment_window)?;
        let baseline_file = baseline::relative_path(
            opts.baseline_file
                .as_deref()
                .unwrap_or(DEFAULT_BASELINE_FILE),
        )?;
        let scan = LockScanOptions::compile(
            RULE_ID,
            LockScanInput {
                include: opts.include,
                exclude: opts.exclude,
                sql_include: opts.sql_include,
                sql_include_locked: opts.sql_include_locked,
                import_specifier: opts.import_specifier,
                executor_names: opts.executor_names,
                extra_executor_names: opts.extra_executor_names,
                exclude_executor_names: opts.exclude_executor_names,
                executor_factory_names: opts.executor_factory_names,
                executor_type_names: opts.executor_type_names,
                executor_option_properties: opts.executor_option_properties,
                executor_options: opts.executor_options,
                trusted_sql_tags: opts.trusted_sql_tags,
                helpers: opts.helpers,
            },
        )?;
        Ok(Self {
            scan,
            baseline_file: no_mistakes_invocation::RepoPath::slash_portable_display(&baseline_file),
            baseline_unanalyzed: opts.baseline_unanalyzed,
            reason_marker,
        })
    }
}
