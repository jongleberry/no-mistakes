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
    let mut live = BTreeMap::<&SqlMigrationDefinition, (&str, Option<&[String]>)>::new();
    let mut findings = Vec::new();
    for (rel, file) in &files {
        if !file.unanalyzable_statements.is_empty()
            || file
                .setting_uses
                .iter()
                .any(|setting| setting.name.eq_ignore_ascii_case("search_path"))
        {
            live.clear();
            continue;
        }
        for event in &file.definition_events {
            match event {
                Event::Create {
                    definition,
                    index_table,
                    line,
                } => {
                    let (original, _) = live
                        .entry(definition)
                        .or_insert((rel, index_table.as_deref()));
                    if *original != rel.as_str() {
                        findings.push(repeated(rel, *line, definition, original));
                    }
                }
                Event::Drop(definition) => live.retain(|key, _| {
                    key.argument_types != definition.argument_types
                        || !overlaps(&key.name, &definition.name)
                }),
                Event::DropIndex(name) => {
                    live.retain(|key, _| key.argument_types.is_some() || !overlaps(&key.name, name))
                }
                Event::DropFunction(name) => {
                    live.retain(|key, _| key.argument_types.is_none() || !overlaps(&key.name, name))
                }
                Event::DropTable(name) => {
                    live.retain(|_, (_, table)| !table.is_some_and(|table| overlaps(table, name)))
                }
                Event::Reset => live.clear(),
            }
        }
    }
    findings
}

fn overlaps(left: &[String], right: &[String]) -> bool {
    left == right || (left.len() == 1 || right.len() == 1) && left.last() == right.last()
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
        format!("{description} was already created in {original}. Remove the repeated definition or document why the replacement is intentional."),
        "repeated-migration-definition",
    )
}
