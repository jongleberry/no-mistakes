use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    prepared_statements, PostgresFindings, VariantFindingDedup,
};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub use evaluate::RULE_ID;
pub(crate) use evaluate::{compile_options, CompiledOptions, Options};
use no_mistakes_postgres_rules::indexed_predicates as evaluate;

crate::prepared_rule_entrypoints!(crate::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let observer = no_mistakes_core::diagnostics::current();
    let all: Result<Vec<PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                let opts = compile_options(&rule.try_rule_options::<Options>()?)?;
                let files = crate::selected_rule_files(root, config, rule, all_files)?;
                let sql_paths = crate::postgres::postgres_sql_paths(root, &files, &opts.schema)?;
                let files = scoped_files(root, &opts, files, &sql_paths);
                let view = facts.for_sql_application_with_advice(index, rule.name.as_deref());
                let anchor = crate::config_diagnostic::ConfigAnchor::resolve(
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
        .collect::<PostgresFindings>()
        .finish())
}
/// The SQL files and application files this application reads.
fn scoped_files(
    root: &Path,
    opts: &CompiledOptions,
    files: Vec<PathBuf>,
    sql_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let sql_files = no_mistakes_core::codebase::check_facts::PathMembership::new(sql_paths);
    files
        .into_iter()
        .filter(|path| {
            let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
            (opts.exclude.is_empty() || !opts.exclude.is_match(&rel))
                && (sql_files.contains(path)
                    || ((no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                        || (crate::postgres::supports_non_ts_sql(path, &opts.embedded)))
                        && (opts.include.is_empty() || opts.include.is_match(&rel))))
        })
        .collect()
}

fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    context: &dyn no_mistakes_core::codebase::check_facts::SqlFactContext,
    anchor: &crate::config_diagnostic::ConfigAnchor,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<PostgresFindings> {
    let paths = crate::postgres::postgres_sql_paths(root, files, &opts.schema)?;
    let inputs = prepared_statements(files, &paths, &opts.embedded, context)?;
    let empty;
    let catalog = if opts.schema_catalog_path.is_empty() {
        empty = crate::postgres::SchemaCatalog::default();
        &empty
    } else {
        context
            .prepared()
            .postgres_schema_catalog(&opts.schema_catalog_path)?
    };
    let mut findings = PostgresFindings::default();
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
        let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, &file.path);
        for (index, call) in file
            .calls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_unanalyzable())
        {
            findings.push(crate::query_gap::unread(
                context,
                file,
                index,
                evaluate::unknown(&rel, call.line as usize, "dynamic SQL"),
            ));
        }
    }
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    for statement in inputs.statements {
        let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, &statement.path);
        use crate::postgres::statements::SqlFactSite;
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &statement.path);
        let before = findings.len();
        for (site, line) in statement.parse_failure_sites() {
            dedup.push(
                &mut findings,
                statement,
                site,
                source.as_deref(),
                evaluate::unknown(&rel, line, "invalid SQL"),
            );
        }
        crate::query_gap::invalid_since(context, statement, &rel, &mut findings, before);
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
