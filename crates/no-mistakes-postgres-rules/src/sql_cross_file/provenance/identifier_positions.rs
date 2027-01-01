//! Placeholder indexes that occupy SQL identifier positions.
use no_mistakes_postgres_engine::{parse_postgres_sql, EmbeddedSqlCall};
use no_mistakes_postgres_sql::erased_visit::VisitErased;
use sqlparser::ast::{Expr, ForValues, ObjectName, PartitionBoundValue, Statement, Value, Visitor};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod walk;

pub fn scans_identifier(call: &EmbeddedSqlCall) -> bool {
    identifier_status(call) == Some(true)
}

pub fn identifier_status(call: &EmbeddedSqlCall) -> Option<bool> {
    if super::super::sql::identifier_placeholder(call) == Some(true) {
        return Some(true);
    }
    let texts = texts(call);
    let mut complete = !texts.is_empty() && !call.variants_truncated();
    for sql in texts {
        match parse_postgres_sql(&sql) {
            Ok(statements) if !indexes(&statements).columns.is_empty() => return Some(true),
            Ok(_) => {}
            Err(_) => complete = false,
        }
    }
    complete.then_some(false)
}

/// Identifier-position placeholder indexes and the highest placeholder index
/// in the recovered text. `None` when a variant does not parse.
pub(super) fn aligned(call: &EmbeddedSqlCall) -> Option<(BTreeSet<u32>, usize)> {
    aligned_with_bounds(call, &mut BTreeSet::new())
}

pub(super) fn aligned_with_bounds(
    call: &EmbeddedSqlCall,
    bounds: &mut BTreeSet<u32>,
) -> Option<(BTreeSet<u32>, usize)> {
    let texts = texts(call);
    if texts.is_empty() {
        return None;
    }
    let mut max_index = 0usize;
    let mut identifiers = BTreeSet::new();
    for sql in &texts {
        max_index = max_index.max(max_in_text(sql));
        let statements = parse_postgres_sql(sql).ok()?;
        // A hole can occupy different positions across variants. Only exclude
        // a quoted range endpoint when there is one complete rendering.
        if texts.len() == 1 && !call.variants_truncated() {
            partition_bounds(&statements, bounds);
        }
        let found = indexes(&statements);
        identifiers.extend(found.relations);
        identifiers.extend(found.columns);
    }
    if identifiers.is_empty() {
        return None;
    }
    Some((identifiers, max_index))
}

fn partition_bounds(statements: &[Statement], bounds: &mut BTreeSet<u32>) {
    for statement in statements {
        let Statement::CreateTable(table) = statement else {
            continue;
        };
        let Some(ForValues::From { from, to }) = &table.for_values else {
            continue;
        };
        for bound in from.iter().chain(to) {
            let PartitionBoundValue::Expr(Expr::Value(value)) = bound else {
                continue;
            };
            if let Value::SingleQuotedString(text) = &value.value {
                walk::note_markers(text, bounds);
            }
        }
    }
}

fn texts(call: &EmbeddedSqlCall) -> Vec<String> {
    if call.variants.is_empty() || call.variants.iter().any(|variant| variant.type_annotation) {
        call.sql_text
            .iter()
            .map(|sql| delimit_markers(sql))
            .collect()
    } else {
        call.variants
            .iter()
            .map(|variant| delimit_markers(&variant.sql_text))
            .collect()
    }
}

/// Identifier-position placeholder indexes in one rendered Rust SQLx execution text.
/// `None` when the text does not parse or no placeholder sits in an identifier position.
pub fn execution_identifier_positions(sql: &str) -> Option<BTreeSet<u32>> {
    parsed_identifier_positions(sql).filter(|positions| !positions.is_empty())
}

/// A parsed statement with only value placeholders has a known empty result.
pub(super) fn parsed_identifier_positions(sql: &str) -> Option<BTreeSet<u32>> {
    let statements = parse_postgres_sql(&delimit_markers(sql)).ok()?;
    let found = indexes(&statements);
    let mut out = found.relations;
    out.extend(found.columns);
    Some(out)
}

/// Markers are numbered 1, 2, ... in text order, so a digit run that extends
/// the expected ordinal is the next literal digit (`${schema}2` reads
/// `sql_placeholder_12`): split it with an underscore.
pub fn delimit_markers(sql: &str) -> String {
    let marker = "sql_placeholder_";
    let mut out = String::with_capacity(sql.len());
    let mut rest = sql;
    let mut ordinal = 0usize;
    while let Some(at) = rest.find(marker) {
        let after = &rest[at + marker.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        ordinal += 1;
        let expected = ordinal.to_string();
        let keep = if digits > expected.len() && after.starts_with(&expected) {
            expected.len()
        } else {
            digits
        };
        out.push_str(&rest[..at + marker.len() + keep]);
        if keep < digits {
            out.push('_');
        }
        rest = &after[keep..];
    }
    out.push_str(rest);
    out
}

fn max_in_text(sql: &str) -> usize {
    let marker = "sql_placeholder_";
    let mut rest = sql;
    let mut max_index = 0usize;
    while let Some(at) = rest.find(marker) {
        let after = &rest[at + marker.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if let Ok(index) = after[..digits].parse::<usize>() {
            max_index = max_index.max(index);
        }
        rest = &after[digits..];
    }
    max_index
}

struct Indexes {
    relations: BTreeSet<u32>,
    columns: BTreeSet<u32>,
}

fn indexes(statements: &[Statement]) -> Indexes {
    let mut found = Indexes {
        relations: BTreeSet::new(),
        columns: BTreeSet::new(),
    };
    for statement in statements {
        let _ = statement.visit_erased(&mut RelationIndexes {
            indexes: &mut found.relations,
        });
        walk::walk_statement(statement, &mut found);
    }
    found
}

struct RelationIndexes<'a> {
    indexes: &'a mut BTreeSet<u32>,
}

impl Visitor for RelationIndexes<'_> {
    type Break = ();
    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        walk::note_name(relation, self.indexes);
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests;
