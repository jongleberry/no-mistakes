use super::RULE_ID;
use crate::held_client::factory_options::compile_transaction_factories;
use crate::held_client::options::{CompiledTransactionFactory, TransactionFactoryOption};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, ExecutorOption, TrustedSqlTag};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RollbackHelperOption {
    pub module: String,
    pub export: String,
    #[serde(default)]
    pub callback_argument: usize,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub executor_option_properties: Vec<String>,
    pub executor_options: Vec<ExecutorOption>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub rollback_helpers: Vec<RollbackHelperOption>,
    pub transaction_factories: Vec<TransactionFactoryOption>,
}

pub struct CompiledOptions {
    pub sql_include: Option<GlobMatcher>,
    pub include: Option<GlobMatcher>,
    pub exclude: Option<GlobMatcher>,
    pub embedded: EmbeddedSqlOptions,
    pub rollback_helpers: Vec<RollbackHelperOption>,
    pub transaction_factories: FxHashMap<(String, String), CompiledTransactionFactory>,
}

impl CompiledOptions {
    pub fn matches_sql(&self, rel: &str) -> bool {
        self.sql_include
            .as_ref()
            .is_some_and(|matcher| matcher.is_match(rel))
    }

    pub fn matches_embedded_path(&self, rel: &str) -> bool {
        let included = self
            .include
            .as_ref()
            .is_none_or(|matcher| matcher.is_match(rel));
        let excluded = self
            .exclude
            .as_ref()
            .is_some_and(|matcher| matcher.is_match(rel));
        included && !excluded
    }
}

pub fn validate_options(options: &Options) -> Result<CompiledOptions> {
    let mut embedded =
        EmbeddedSqlOptions::configured(&options.import_specifier, &options.executor_names)
            .with_extra_executor_names(options.extra_executor_names.as_deref())
            .with_exclude_executor_names(&options.exclude_executor_names)
            .with_scoped_executors(
                &options.executor_factory_names,
                &options.executor_type_names,
            )
            .with_executor_option_properties(&options.executor_option_properties)
            .with_executor_options(&options.executor_options)
            .with_trusted_sql_tags(&options.trusted_sql_tags);
    embedded.track_explain_write_rollback = true;
    embedded.track_explain_factory_handles = !options.transaction_factories.is_empty();
    embedded.track_explain_factory_disposal = options
        .transaction_factories
        .iter()
        .any(|factory| factory.rollback_on_dispose);

    if options.sql_include.is_empty() && !embedded.selects_executors() {
        bail!(
            "{RULE_ID} requires options.sqlInclude or an executor configuration (importSpecifier / executorNames)"
        );
    }

    let sql_include = (!options.sql_include.is_empty())
        .then(|| GlobMatcher::new(&options.sql_include, &format!("{RULE_ID} sqlInclude")))
        .transpose()?;
    let include = (!options.include.is_empty())
        .then(|| GlobMatcher::new(&options.include, &format!("{RULE_ID} include")))
        .transpose()?;
    let exclude = (!options.exclude.is_empty())
        .then(|| GlobMatcher::new(&options.exclude, &format!("{RULE_ID} exclude")))
        .transpose()?;

    let mut seen = FxHashSet::default();
    let mut rollback_helpers = Vec::with_capacity(options.rollback_helpers.len());
    for helper in &options.rollback_helpers {
        let module = helper.module.trim();
        let export = helper.export.trim();
        if module.is_empty() || export.is_empty() {
            bail!("{RULE_ID}: options.rollbackHelpers needs a non-empty module and export");
        }
        let normalized = module.strip_prefix("./").unwrap_or(module);
        if !seen.insert((
            normalized.to_owned(),
            export.to_owned(),
            helper.callback_argument,
        )) {
            bail!("{RULE_ID}: options.rollbackHelpers lists `{module}#{export}` more than once");
        }
        rollback_helpers.push(RollbackHelperOption {
            module: normalized.to_owned(),
            export: export.to_owned(),
            callback_argument: helper.callback_argument,
        });
    }

    Ok(CompiledOptions {
        sql_include,
        include,
        exclude,
        embedded,
        rollback_helpers,
        transaction_factories: compile_transaction_factories(
            RULE_ID,
            &options.transaction_factories,
        )?,
    })
}
