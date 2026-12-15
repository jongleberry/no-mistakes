use super::path_filter::GlobMatcher;
use super::RuleFinding;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::PostgresSchemaOptions;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod scan;

use no_mistakes_postgres_rules::no_duplicate_keyed_lookups as evaluator;
pub(crate) use no_mistakes_postgres_rules::no_duplicate_keyed_lookups::Options;
pub use no_mistakes_postgres_rules::no_duplicate_keyed_lookups::RULE_ID;
pub(in crate::codebase::rules) struct CompiledOptions {
    include: GlobMatcher,
    exclude: GlobMatcher,
    pub(super) schema: PostgresSchemaOptions,
    policy: evaluator::CompiledOptions,
}
impl CompiledOptions {
    fn includes(&self, rel: &str, sql: bool) -> bool {
        if !self.exclude.is_empty() && self.exclude.is_match(rel) {
            return false;
        }
        if rel.ends_with(".sql") {
            return sql;
        }
        crate::codebase::dependencies::extract::is_indexable(Path::new(rel))
            && (self.include.is_empty() || self.include.is_match(rel))
    }
}

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let observer = crate::diagnostics::current();
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let opts: Options = rule.try_rule_options()?;
                let compiled = compile_options(&opts)?;
                let files = super::selected_rule_files(root, config, rule, all_files)?;
                let sql_paths =
                    crate::codebase::postgres::postgres_sql_paths(root, &files, &compiled.schema)?;
                let sql = crate::codebase::check_facts::PathMembership::new(&sql_paths);
                let files: Vec<PathBuf> = files
                    .into_iter()
                    .filter(|path| {
                        compiled.includes(&relative_slash_path(root, path), sql.contains(path))
                    })
                    .collect();
                let view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
                let mut findings = scan::scan(
                    root,
                    &compiled.policy,
                    &files,
                    &view as &dyn SqlFactContext,
                    sources,
                )?;
                if let Some(message) = &rule.message {
                    for located in &mut findings.0 {
                        located.finding.message = format!("{message}: {}", located.finding.message);
                    }
                }
                Ok(findings)
            })
        })
        .collect();
    Ok(all?
        .into_iter()
        .flatten()
        .collect::<super::PostgresFindings>()
        .finish())
}

pub(in crate::codebase::rules) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    let sql_include = if opts.sql_include_locked || !opts.sql_include.is_empty() {
        opts.sql_include.clone()
    } else {
        Vec::new()
    };
    Ok(CompiledOptions {
        include,
        exclude,
        schema: PostgresSchemaOptions { sql_include },
        policy: evaluator::compile_options(opts)?,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
