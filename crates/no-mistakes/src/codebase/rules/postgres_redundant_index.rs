use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::PostgresSchemaOptions;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_postgres_sql::idents::{
    catalog_name_key, parse_relation_identity, relation_suffix_name,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod catalog;
#[path = "postgres_redundant_index/scan/findings.rs"]
mod findings;
mod order;
mod redundancy;
mod scan;

pub const RULE_ID: &str = "postgres-redundant-index";
const DEFAULT_ALLOW_DIRECTIVE: &str = "redundant-index-allow";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) schema_catalog_path: String,
    pub(crate) use_schema_catalog: bool,
    pub(crate) sql_include: Vec<String>,
    #[serde(default)]
    pub(crate) sql_include_locked: bool,
    pub(crate) allow_directive: String,
    pub(crate) allowed_indexes: Vec<String>,
    pub(crate) advise_narrower_partial_twins: bool,
    pub(crate) narrower_partial_twin_reasons: BTreeMap<String, String>,
}

struct CompiledOptions {
    schema: PostgresSchemaOptions,
    allow_directive: String,
    allowed_indexes: BTreeSet<String>,
    sql_allowed_index_names: BTreeMap<String, Vec<String>>,
    narrower_partial_twin_reasons: BTreeMap<String, String>,
}

impl CompiledOptions {
    fn record_allowed_sql_index(
        &self,
        index: &crate::codebase::postgres::SqlCreateIndexMetadata,
        name: &str,
        key: &str,
        used: &mut BTreeSet<String>,
    ) -> bool {
        let canonical = index.table_identity.as_deref().unwrap_or(&index.table_name);
        let identity = format!("{canonical}.{name}");
        let mut matched = false;
        if let Some(names) = self.sql_allowed_index_names.get(&identity) {
            used.extend(names.iter().cloned());
            matched = true;
        }
        let literal_table = canonical == index.table_name;
        if literal_table && self.allowed_indexes.contains(key) {
            used.insert(key.into());
            matched = true;
        }
        let raw = relation_suffix_name(name);
        let raw_key = format!("{}.{raw}", index.table_name);
        if literal_table
            && raw_key != key
            && catalog_name_key(&raw) == name
            && self.allowed_indexes.contains(&raw_key)
        {
            used.insert(raw_key);
            matched = true;
        }
        matched
    }
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let mut catalog_findings = std::collections::BTreeMap::new();
    super::run_rule_applications(config, RULE_ID, |rule| {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile_options(&options);
        let path = &options.schema_catalog_path;
        anyhow::ensure!(
            !options.use_schema_catalog || !path.is_empty(),
            "{RULE_ID}: useSchemaCatalog requires schemaCatalogPath"
        );
        anyhow::ensure!(
            !options.advise_narrower_partial_twins || options.use_schema_catalog,
            "{RULE_ID}: adviseNarrowerPartialTwins requires useSchemaCatalog"
        );
        anyhow::ensure!(
            options
                .narrower_partial_twin_reasons
                .iter()
                .all(|(name, reason)| !name.trim().is_empty() && !reason.trim().is_empty()),
            "{RULE_ID}: narrowerPartialTwinReasons requires an index name and a nonempty reason"
        );
        if !options.use_schema_catalog {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            return scan::scan(root, &compiled, &files, sources, facts);
        }
        let Some(schema) = super::selected_schema_catalog(root, config, rule, facts, path)? else {
            return Ok(Vec::new());
        };
        let mut findings = if options.advise_narrower_partial_twins {
            let files =
                super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
            catalog::twins::Context {
                root,
                files: &files,
                sources,
                facts,
                options: &compiled,
            }
            .advise(path, schema)?
        } else {
            Vec::new()
        };
        let redundant = match catalog_findings.entry(path.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(catalog::scan(schema)?)
            }
        };
        findings.extend(catalog::findings(path, redundant, &compiled));
        Ok(findings)
    })
}

fn compile_options(opts: &Options) -> CompiledOptions {
    let mut sql_allowed_index_names = BTreeMap::<String, Vec<String>>::new();
    for name in &opts.allowed_indexes {
        if let Some(identity) = parse_relation_identity(name) {
            sql_allowed_index_names
                .entry(identity)
                .or_default()
                .push(name.clone());
        }
    }
    CompiledOptions {
        schema: super::schema_options(&opts.sql_include, opts.sql_include_locked),
        allow_directive: if opts.allow_directive.is_empty() {
            DEFAULT_ALLOW_DIRECTIVE.to_string()
        } else {
            opts.allow_directive.clone()
        },
        allowed_indexes: opts.allowed_indexes.iter().cloned().collect(),
        sql_allowed_index_names,
        narrower_partial_twin_reasons: opts.narrower_partial_twin_reasons.clone(),
    }
}

fn sql_rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
