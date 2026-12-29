use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub use evaluate::RULE_ID;
pub(crate) use evaluate::{compile_options, CompiledOptions, Options};
use no_mistakes_postgres_rules::indexed_predicates as evaluate;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let observer = crate::diagnostics::current();
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let opts = compile_options(&rule.try_rule_options::<Options>()?)?;
                let files = super::selected_rule_files(root, config, rule, all_files)?;
                let sql_paths =
                    crate::codebase::postgres::postgres_sql_paths(root, &files, &opts.schema)?;
                let files = scoped_files(root, &opts, files, &sql_paths);
                let view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
                let anchor = super::config_diagnostic::ConfigAnchor::resolve(
                    root,
                    config,
                    Some(sources),
                    rule,
                );
                let mut findings = scan(root, &opts, &files, &view, &anchor, sources)?;
                if let Some(message) = &rule.message {
                    for located in &mut findings.0 {
                        located.finding.message = with_message(
                            Some(message),
                            std::mem::take(&mut located.finding.message),
                        );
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
/// The SQL files and application files this application reads.
fn scoped_files(
    root: &Path,
    opts: &CompiledOptions,
    files: Vec<PathBuf>,
    sql_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let sql_files = crate::codebase::check_facts::PathMembership::new(sql_paths);
    files
        .into_iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            (opts.exclude.is_empty() || !opts.exclude.is_match(&rel))
                && (sql_files.contains(path)
                    || ((crate::codebase::dependencies::extract::is_indexable(path)
                        || (crate::codebase::postgres::supports_non_ts_sql(path, &opts.embedded)))
                        && (opts.include.is_empty() || opts.include.is_match(&rel))))
        })
        .collect()
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    context: &dyn crate::codebase::check_facts::SqlFactContext,
    anchor: &super::config_diagnostic::ConfigAnchor,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<super::PostgresFindings> {
    let paths = crate::codebase::postgres::postgres_sql_paths(root, files, &opts.schema)?;
    let inputs = super::prepared_statements(files, &paths, &opts.embedded, context)?;
    let empty;
    let catalog = if opts.schema_catalog_path.is_empty() {
        empty = crate::codebase::postgres::SchemaCatalog::default();
        &empty
    } else {
        context
            .prepared()
            .postgres_schema_catalog(&opts.schema_catalog_path)?
    };
    let mut findings = super::PostgresFindings::default();
    for (i, name) in opts.tables.iter().enumerate() {
        if catalog.relation(name).is_none() {
            let message = format!("tables entry {name} matches no known table. Check the name, sqlInclude and schemaCatalogPath.");
            findings.push(anchor.emit(
                RULE_ID,
                anchor.option_item_line("tables", i),
                message,
                Some(name.clone()),
                Some("unanalyzable".into()),
            ));
        }
    }
    for file in inputs.embedded {
        let rel = crate::codebase::ts_source::relative_slash_path(root, &file.path);
        for call in file.calls.iter().filter(|c| c.is_unanalyzable()) {
            findings.push(evaluate::unknown(&rel, call.line as usize, "dynamic SQL"));
        }
    }
    let mut dedup = super::VariantFindingDedup::for_root(root, sources);
    for statement in inputs.statements {
        let rel = crate::codebase::ts_source::relative_slash_path(root, &statement.path);
        use crate::codebase::postgres::statements::SqlFactSite;
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &statement.path);
        for (site, line) in statement.parse_failure_sites() {
            dedup.push(
                &mut findings,
                statement,
                site,
                source.as_deref(),
                evaluate::unknown(&rel, line, "invalid SQL"),
            );
        }
        let mut check = |relations: &[no_mistakes_postgres_sql::SqlRelationPredicateFact],
                         group,
                         site: fn(usize, usize) -> SqlFactSite| {
            for (i, relation) in relations.iter().enumerate() {
                if let Some(finding) = evaluate::evaluate(opts, catalog, &rel, relation) {
                    dedup.push(
                        &mut findings,
                        statement,
                        site(group, i),
                        source.as_deref(),
                        finding,
                    );
                }
            }
        };
        for (i, select) in statement.selects.iter().enumerate() {
            check(&select.relations, i, SqlFactSite::Relation);
        }
        for (i, update) in statement.updates.iter().enumerate() {
            check(update, i, SqlFactSite::UpdateRelation);
        }
        for (i, delete) in statement.deletes.iter().enumerate() {
            check(delete, i, SqlFactSite::DeleteRelation);
        }
    }
    findings.sort();
    Ok(findings)
}
