mod index_effects;
mod search_path;

use self::{
    index_effects::{LiveDefinition, LiveDefinitions, TableParents},
    search_path::SearchPath,
};
use super::{findings::finding, order::cmp_sql_rel, sql_rel, CompiledOptions};
use crate::codebase::postgres::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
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
    let mut live = LiveDefinitions::new();
    let mut parents = TableParents::default();
    let mut transaction_parents = None;
    let mut findings = Vec::new();
    let mut search_path = SearchPath::default();
    for (rel, file) in &files {
        let mut temporary_tables = BTreeMap::<&String, bool>::new();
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
            parents = TableParents::default();
            transaction_parents = None;
            if unmodeled_setting || modeled_settings != 0 {
                search_path.invalidate();
            } else {
                search_path.barrier();
            }
        }
        for event in &file.definition_events {
            match event {
                Event::SearchPath { default, local, .. } => {
                    live.clear();
                    if skip_definitions {
                        search_path.invalidate();
                    } else {
                        search_path.set(*default, *local);
                    }
                }
                Event::TransactionStart => {
                    search_path.begin();
                    transaction_parents.get_or_insert_with(|| parents.clone());
                }
                Event::TransactionEnd { chain, rolled_back } => {
                    search_path.end(*chain, *rolled_back);
                    temporary_tables.retain(|_, on_commit_drop| !*on_commit_drop);
                    let original_parents = transaction_parents.take();
                    if *rolled_back {
                        live.clear();
                        parents = original_parents.unwrap_or_default();
                    }
                    if *chain {
                        transaction_parents = Some(parents.clone());
                    }
                }
                Event::Reset => {
                    live.clear();
                    parents = TableParents::default();
                    search_path.barrier();
                }
                Event::TemporaryTable {
                    name,
                    on_commit_drop,
                } => {
                    temporary_tables.insert(name, *on_commit_drop);
                }
                Event::TableInheritance {
                    table,
                    parent,
                    add,
                    partition,
                    qualified,
                } => {
                    if !skip_definitions && (*qualified || search_path.known()) {
                        parents.update(table, parent, *add, *partition);
                    }
                }
                Event::DropTable { table, qualified } => {
                    live.clear();
                    if *qualified || search_path.known() {
                        parents.drop_table(table);
                    } else {
                        parents = TableParents::default();
                    }
                }
                Event::AlterIndexOwner {
                    table,
                    effect,
                    qualified,
                } => {
                    if !skip_definitions && (*qualified || search_path.known()) {
                        index_effects::apply(&mut live, table, effect, &mut parents);
                    }
                }
                _ if skip_definitions || !search_path.known() => {}
                Event::ResetFunctions => {
                    live.retain(|definition, _| definition.argument_types.is_none());
                }
                Event::Create {
                    definition,
                    unqualified_index_table,
                    index_owner,
                    line,
                } => {
                    if unqualified_index_table
                        .as_ref()
                        .is_some_and(|table| temporary_tables.contains_key(table))
                    {
                        continue;
                    }
                    let original = live
                        .entry(definition)
                        .or_insert_with(|| LiveDefinition::new(rel, index_owner.as_ref()));
                    if original.file != rel.as_str() {
                        findings.push(repeated(rel, *line, definition, original.file));
                    }
                }
                Event::Drop(definition) => {
                    live.remove(definition);
                }
                Event::DropIndex(name) => {
                    index_effects::drop_index(&mut live, name, &parents);
                }
                Event::DropFunction(name) => {
                    live.retain(|key, _| key.argument_types.is_none() || key.name != *name);
                }
            }
        }
        search_path.finish_file();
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
