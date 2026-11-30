use super::{findings::finding, order::cmp_sql_rel, sql_rel, CompiledOptions};
use crate::codebase::postgres::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn scan(
    root: &Path,
    schema: &[&SqlSchemaFileFacts],
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    if !opts.detect_repeated_definitions {
        return Vec::new();
    }
    let mut files: Vec<_> = schema
        .iter()
        .map(|file| (sql_rel(root, &file.path), *file))
        .collect();
    files.sort_by(|left, right| cmp_sql_rel(&left.0, &right.0));
    let mut live = BTreeMap::<&SqlMigrationDefinition, &str>::new();
    let mut findings = Vec::new();
    let mut search_path_known = true;
    let mut transaction_open = false;
    let mut pending_default_path = false;
    let mut temporary_tables = BTreeSet::new();
    for (rel, file) in &files {
        let search_path_settings = file
            .setting_uses
            .iter()
            .filter(|setting| setting.name.eq_ignore_ascii_case("search_path"))
            .count();
        let modeled_settings = file
            .definition_events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::SearchPath {
                        assignment: true,
                        ..
                    }
                )
            })
            .count();
        let unmodeled_setting = search_path_settings > modeled_settings;
        let skip_definitions = unmodeled_setting || !file.unanalyzable_statements.is_empty();
        if skip_definitions {
            live.clear();
            search_path_known &= !unmodeled_setting && modeled_settings == 0;
            pending_default_path = false;
        }
        for event in &file.definition_events {
            match event {
                Event::SearchPath { default, .. } => {
                    live.clear();
                    search_path_known = !skip_definitions && *default && !transaction_open;
                    pending_default_path = !skip_definitions && *default && transaction_open;
                }
                Event::TransactionStart => transaction_open = true,
                Event::TransactionEnd { chain, rolled_back } => {
                    if transaction_open && pending_default_path && !*rolled_back {
                        search_path_known = true;
                    }
                    transaction_open = *chain;
                    temporary_tables.clear();
                    pending_default_path = false;
                    if *rolled_back {
                        live.clear();
                    }
                }
                Event::Reset => {
                    live.clear();
                    pending_default_path = false;
                }
                Event::TemporaryTableOnCommitDrop(name) => {
                    temporary_tables.insert(name);
                }
                _ if skip_definitions || !search_path_known => {}
                Event::Create {
                    definition,
                    unqualified_index_table,
                    line,
                } => {
                    if unqualified_index_table
                        .as_ref()
                        .is_some_and(|table| temporary_tables.contains(table))
                    {
                        continue;
                    }
                    let original = live.entry(definition).or_insert(rel);
                    if *original != rel.as_str() {
                        findings.push(repeated(rel, *line, definition, original));
                    }
                }
                Event::Drop(definition) => {
                    live.remove(definition);
                }
                Event::DropIndex(name) => {
                    live.retain(|key, _| key.argument_types.is_some() || key.name != *name);
                }
                Event::DropFunction(name) => {
                    live.retain(|key, _| key.argument_types.is_none() || key.name != *name);
                }
            }
        }
    }
    findings
}

fn repeated(
    rel: &str,
    line: usize,
    definition: &SqlMigrationDefinition,
    original: &str,
) -> RuleFinding {
    let name = definition
        .name
        .iter()
        .map(|part| format!("\"{}\"", part.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(".");
    let description = match &definition.argument_types {
        Some(args) => format!("function {name}({})", args.join(", ")),
        None => format!("index {name}"),
    };
    finding(
        rel,
        line,
        format!(
            "{description} was already created in {original}. Remove the repeated definition or document why the replacement is intentional."
        ),
        "repeated-migration-definition",
    )
}
