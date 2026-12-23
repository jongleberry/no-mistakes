use super::compile::canonical_base_type;
use super::compiled::{Compiled, NameTypeMode};
use super::foreign::foreign_key_texts;
use super::require::require_text;
use super::reserved::reserved_texts;
use super::singular::join_or;
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

mod table_evaluation;

pub use table_evaluation::{evaluate_table, finish_evaluation, TableEvaluation};

pub struct Evaluation {
    pub findings: Vec<RuleFinding>,
    pub used_ignore_patterns: Vec<bool>,
}

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Evaluation {
    use rayon::prelude::*;
    let tables = catalog.logical_tables().collect::<Vec<_>>();
    let table_evaluation = tables
        .into_par_iter()
        .map(|table| evaluate_table(catalog, compiled, path, table))
        .reduce(TableEvaluation::empty, TableEvaluation::merge);
    finish_evaluation(catalog, compiled, path, table_evaluation)
}

fn ignore_matches(ignore: &[regex::Regex], table_name: &str) -> BTreeSet<usize> {
    ignore
        .iter()
        .enumerate()
        .filter_map(|(index, pattern)| pattern.is_match(table_name).then_some(index))
        .collect()
}

fn column_texts(
    column: &CatalogColumn,
    table: &CatalogTable,
    catalog: &SchemaCatalog,
    compiled: &Compiled,
) -> Vec<String> {
    let mut texts = Vec::new();
    let type_known = catalog.shape_column_type_known(&table.name, &column.name);
    if type_known && (!compiled.type_rules.is_empty() || !compiled.name_type_rules.is_empty()) {
        let canonical_type = canonical_base_type(column.authored_data_type());
        texts.extend(type_texts(column, &canonical_type, compiled));
        texts.extend(name_type_texts(column, &canonical_type, compiled));
    }
    if let Some(text) = forbidden_text(column, compiled) {
        texts.push(text);
    }
    texts.extend(foreign_key_texts(column, table, compiled));
    if !catalog.shape_category_known(&table.name, Category::Constraints) {
        return texts;
    }
    let reserved = reserved_texts(column, table, catalog, compiled, type_known);
    let reserved_hit = !reserved.is_empty();
    texts.extend(reserved);
    if type_known && !reserved_hit {
        texts.extend(require_text(column, table, catalog, compiled));
    }
    texts
}

fn type_texts(column: &CatalogColumn, canonical_type: &str, compiled: &Compiled) -> Vec<String> {
    compiled
        .type_rules
        .iter()
        .filter(|rule| {
            rule.canonical_types.iter().any(|ty| ty == canonical_type)
                && !rule.pattern.is_match(&column.name)
        })
        .map(|rule| {
            let mut text = format!(
                "{} column name does not match {}",
                column.authored_data_type(),
                rule.raw
            );
            if let Some(hint) = &rule.hint {
                text.push_str(&format!(" ({hint})"));
            }
            text
        })
        .collect()
}

fn name_type_texts(
    column: &CatalogColumn,
    canonical_type: &str,
    compiled: &Compiled,
) -> Vec<String> {
    compiled
        .name_type_rules
        .iter()
        .filter_map(|rule| {
            if !rule.pattern.is_match(&column.name) {
                return None;
            }
            let mut text = match &rule.mode {
                NameTypeMode::Allowed { display, canonical }
                    if !canonical.iter().any(|ty| ty == canonical_type) =>
                {
                    format!(
                        "column name matches {} but its type is {}; use {}",
                        rule.raw,
                        column.authored_data_type(),
                        join_or(display)
                    )
                }
                NameTypeMode::Forbidden(forbidden)
                    if forbidden.iter().any(|ty| ty == canonical_type) =>
                {
                    format!(
                        "column name matches {} and its type {} is forbidden",
                        rule.raw,
                        column.authored_data_type()
                    )
                }
                _ => return None,
            };
            if let Some(hint) = &rule.hint {
                text.push_str(&format!(" ({hint})"));
            }
            Some(text)
        })
        .collect()
}

fn forbidden_text(column: &CatalogColumn, compiled: &Compiled) -> Option<String> {
    compiled
        .forbidden
        .iter()
        .find(|rule| rule.pattern.is_match(&column.name))
        .map(|rule| {
            format!(
                "column name matches forbidden pattern {}; {}",
                rule.raw, rule.hint
            )
        })
}

fn apply_message<'a>(compiled: &Compiled, findings: impl Iterator<Item = &'a mut RuleFinding>) {
    let Some(message) = compiled
        .message
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    else {
        return;
    };
    for finding in findings {
        finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
    }
}
