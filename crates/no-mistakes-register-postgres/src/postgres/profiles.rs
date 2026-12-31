use super::EmbeddedSqlOptions;
use anyhow::Result;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_core::config::v2::schema::postgres_executors::PREPARED_EMBEDDED_SQL_RULE_IDS;

pub use no_mistakes_postgres_engine::profiles::load_schema_catalogs;
use no_mistakes_postgres_engine::profiles::EmbeddedSqlRuleOptions;
pub use no_mistakes_postgres_engine::profiles::SCHEMA_CATALOG_RULE_IDS;

// Insert rules fall back to max for legacy inputs. A low request must
// not opt into a new Rust executor surface through that fallback.
fn non_ts_effort(config: &NoMistakesConfig, rule: &RuleDef) -> Result<bool> {
    let analysis = match rule.rule.as_str() {
        "postgres-conflict-ordering"
        | "postgres-idempotent-insert"
        | "postgres-no-generated-column-writes"
        | "postgres-json-relation-ids" => config.requested_rule_analysis(rule)?,
        _ => config.effective_rule_analysis(rule)?,
    };
    Ok(analysis.effort != no_mistakes_core::config::v2::Effort::Low)
}

fn reads_non_ts(
    config: &NoMistakesConfig,
    rule: &RuleDef,
    profile: &EmbeddedSqlOptions,
) -> Result<bool> {
    Ok(non_ts_effort(config, rule)?
        && (scans::supports_non_ts(&rule.rule)
            || no_mistakes_postgres_engine::profiles::admits_sqlx_rule(&rule.rule, profile)))
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CatalogRuleOptions {
    schema_catalog_path: String,
    use_schema_catalog: bool,
    sql_include_locked: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GeneratedColumnPredicateCatalogOptions {
    schema_catalog_paths: Vec<String>,
}

#[doc(hidden)]
pub fn validate_embedded_sql_rule_options(rule: &RuleDef) -> Result<()> {
    if PREPARED_EMBEDDED_SQL_RULE_IDS.contains(&rule.rule.as_str()) {
        rule.try_rule_options::<EmbeddedSqlRuleOptions>()?;
    }
    Ok(())
}

pub fn embedded_profile_for_rule(rule: &RuleDef) -> Result<EmbeddedSqlOptions> {
    let options = rule.try_rule_options()?;
    Ok(collect::embedded_profile(&rule.rule, &options))
}

/// Resolve every distinct embedded-SQL projection requested by the supplied
/// configured rules. Unknown rule-specific options are deliberately ignored;
/// their owning rule validates the complete option object.
pub fn configured_embedded_sql_options(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Vec<EmbeddedSqlOptions>> {
    Ok(configured_embedded_sql_options_with_annotation(config, rule_ids)?.0)
}

type AnnotatedSqlProfiles = (
    Vec<EmbeddedSqlOptions>,
    Vec<EmbeddedSqlOptions>,
    scans::EmbeddedSqlRuleScans,
);

pub fn configured_embedded_sql_options_for_checks(
    config: &NoMistakesConfig,
) -> Result<Vec<EmbeddedSqlOptions>> {
    configured_embedded_sql_options(config, PREPARED_EMBEDDED_SQL_RULE_IDS)
}

pub fn configured_schema_catalog_paths(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Vec<String>> {
    let mut paths = Vec::new();
    for rule_id in rule_ids {
        for rule in config.rule_applications(rule_id) {
            let options: CatalogRuleOptions = rule.try_rule_options()?;
            if *rule_id == "postgres-generated-column-predicates" {
                let predicate: GeneratedColumnPredicateCatalogOptions = rule.try_rule_options()?;
                for path in predicate.schema_catalog_paths {
                    paths.push(no_mistakes_invocation::RepoPath::slash_os_display(
                        &super::catalog::normalize_catalog_path(&path)?,
                    ));
                }
            }
            let opted_out = *rule_id == "postgres-redundant-index" && !options.use_schema_catalog;
            let path = if matches!(
                *rule_id,
                "postgres-no-duplicate-keyed-lookups" | "postgres-idempotent-insert"
            ) {
                options.schema_catalog_path.trim()
            } else {
                &options.schema_catalog_path
            };
            if !opted_out && !path.is_empty() {
                if *rule_id == "postgres-idempotent-insert" && options.sql_include_locked {
                    if let Ok(normalized) = super::catalog::normalize_catalog_path(path) {
                        paths.push(no_mistakes_invocation::RepoPath::slash_os_display(
                            &normalized,
                        ));
                    }
                } else {
                    paths.push(no_mistakes_invocation::RepoPath::slash_os_display(
                        &super::catalog::normalize_catalog_path(path)?,
                    ));
                }
            }
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Build one standalone request-scoped fact map for callers that do not
/// already own aggregate check facts. Every configured projection is derived
/// from the same parsed program for each file.
pub fn prepare_embedded_sql_facts(
    root: &Path,
    files: &[PathBuf],
    sources: Arc<no_mistakes_core::codebase::ts_source::SourceStore>,
    profiles: Vec<EmbeddedSqlOptions>,
    postgres_schema_catalog_paths: Vec<String>,
) -> no_mistakes_core::codebase::check_facts::CheckFactMap {
    no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        files.to_vec(),
        Vec::new(),
        no_mistakes_core::codebase::check_facts::CheckFactPlan {
            embedded_sql: !profiles.is_empty(),
            embedded_sql_options: profiles,
            postgres_schema_catalog_paths,
            ..Default::default()
        },
        None,
        sources,
    )
}

#[cfg(test)]
mod executor_names_tests;
mod lock_inventory;
mod sql_include;
#[cfg(test)]
mod tests;
pub(super) use sql_include::has_query_input;
pub use sql_include::source_matcher;
use sql_include::sql_patterns;
mod prepare;
mod prepare_requests;
pub(crate) mod scans;
#[doc(hidden)]
pub use lock_inventory::{configure_lock_inventory_helper_call_sites, helper_call_site_files};
#[doc(hidden)]
pub use prepare::prepare_rule_sql_facts;
mod annotation_effort;
mod collect;
pub(crate) mod plan;
use collect::configured_embedded_sql_options_with_annotation;
pub use plan::{assign_prepared_embedded_sql_options, configure_prepared_postgres_plan};
