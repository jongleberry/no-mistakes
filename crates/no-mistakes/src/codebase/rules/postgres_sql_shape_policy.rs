use super::path_filter::GlobMatcher;
use crate::codebase::postgres::{EmbeddedSqlOptions, PostgresSchemaOptions};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod audit;
mod catalog_predicates;
mod functions;
mod iteration;
mod query_expressions;
mod lookup_inserts;
mod scan;
mod statement_shapes;
mod union_per_item;

pub const RULE_ID: &str = "postgres-sql-shape-policy";

mod shapes;
pub(crate) use shapes::requires_schema_catalog;
use shapes::*;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
    pub(crate) sql_include: Vec<String>,
    pub(crate) schema_catalog_path: String,
    #[serde(default)]
    pub(crate) sql_include_locked: bool,
    pub(crate) import_specifier: String,
    pub(crate) executor_names: Vec<String>,
    pub(crate) extra_executor_names: Option<Vec<String>>,
    pub(crate) exclude_executor_names: Vec<String>,
    pub(crate) executor_factory_names: Vec<String>,
    pub(crate) executor_type_names: Vec<String>,
    pub(crate) trusted_sql_tags: Vec<crate::codebase::postgres::TrustedSqlTag>,
    pub(crate) upsert_overwrite_reasons: std::collections::BTreeMap<String, String>,
    pub(crate) lookup_tables: Vec<String>,
    pub(crate) banned_shapes: Vec<String>,
    pub(crate) unanalyzable_sql: String,
    pub(crate) shape_options: iteration::ShapeOptions,
}

pub(crate) struct CompiledOptions {
    include: GlobMatcher,
    exclude: GlobMatcher,
    schema: PostgresSchemaOptions,
    schema_catalog_path: String,
    embedded: EmbeddedSqlOptions,
    fail_unanalyzable: bool,
    fail_standalone_unanalyzable: bool,
    advise_unanalyzable: bool,
    shapes: BannedShapes,
    iteration: iteration::IterationOptions,
    banned_functions: Vec<functions::CompiledFunction>,
    upsert_overwrite_reasons: std::collections::BTreeMap<String, String>,
    lookup_tables: std::collections::BTreeSet<String>,
}

impl CompiledOptions {
    fn includes(&self, rel: &str) -> bool {
        (self.include.is_empty() || self.include.is_match(rel))
            && (self.exclude.is_empty() || !self.exclude.is_match(rel))
    }
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_included_postgres_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let mut compiled = compile_options(&options)?;
            if rule.delegate_sql_gaps {
                compiled.fail_unanalyzable = false;
                compiled.advise_unanalyzable = false;
            }
            if compiled.shapes.keyset_only_sweep
                && !options
                    .shape_options
                    .keyset_only_sweep
                    .ignore_tables
                    .is_empty()
            {
                compiled.iteration.audit = Some(audit::SweepAudit::new(
                    root, config, rule, all_files, sources, &options, &compiled,
                )?);
            }
            Ok(compiled)
        },
        |compiled, rel| compiled.includes(rel),
        |root, compiled, files, sources, facts| {
            let mut findings = scan::scan(root, compiled, files, sources, facts)?;
            if let Some(audit) = &compiled.iteration.audit {
                findings.extend(audit.finish());
            }
            Ok(findings)
        },
    )
}

pub(crate) fn configure_embedded_profile(
    profile: &mut EmbeddedSqlOptions,
    banned_shapes: &[String],
) {
    profile.track_runtime_loop_appends = banned_shapes
        .iter()
        .any(|shape| shape.eq_ignore_ascii_case(UNION_ARM_PER_ITEM));
    profile.track_lookup_key_bindings = banned_shapes
        .iter()
        .any(|shape| shape.eq_ignore_ascii_case(LOOKUP_INSERT_BEFORE_READ));
}

pub(crate) fn catalog_shapes_configured(shapes: &[String]) -> bool {
    shapes.iter().any(|shape| {
        [DISJOINT_TARGET_OR, VACUOUS_NOT_NULL_OR, UPSERT_OVERWRITES_ALL]
            .iter()
            .any(|name| shape.eq_ignore_ascii_case(name))
    })
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    let shapes = banned_shapes(&opts.banned_shapes)?;
    if shapes.requires_schema_catalog()
        && opts.schema_catalog_path.trim().is_empty()
    {
        return Err(no_mistakes_postgres_engine::catalog::MissingCatalogPath::new(
            format!("{RULE_ID}: catalog-backed shapes require schemaCatalogPath"),
        ).into());
    }
    let lookup_tables =
        lookup_inserts::compile(&opts.lookup_tables, shapes.lookup_insert_before_read)?;
    let mut embedded = EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
        .with_extra_executor_names(opts.extra_executor_names.as_deref())
        .with_exclude_executor_names(&opts.exclude_executor_names)
        .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
        .with_trusted_sql_tags(&opts.trusted_sql_tags);
    configure_embedded_profile(&mut embedded, &opts.banned_shapes);
    let fail_unanalyzable = crate::codebase::postgres::fail_unanalyzable_sql(
        RULE_ID,
        &opts.unanalyzable_sql,
    )?;
    Ok(CompiledOptions {
        include,
        exclude,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        schema: PostgresSchemaOptions {
            sql_include: crate::codebase::postgres::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        embedded,
        lookup_tables,
        fail_unanalyzable,
        fail_standalone_unanalyzable: fail_unanalyzable,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
        shapes,
        upsert_overwrite_reasons: opts.upsert_overwrite_reasons.clone(),
        banned_functions: functions::compile(
            &opts.shape_options.banned_function_call,
            shapes.banned_function_call,
        )?,
        iteration: iteration::compile(&opts.shape_options)?,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod select_all_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod shape_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followup_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod implicit_fetch_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod review_fix_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod merge_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod prepared_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod table_sweep_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod function_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod function_projection_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod clause_tests;

mod select_findings;
