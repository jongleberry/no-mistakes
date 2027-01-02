//! Evidence for IS NULL on the nullable side of a direct LEFT JOIN.
mod condition;
mod exists;
use super::predicates::base_table;
use crate::idents::{ident_key, unwrap_expr};
use crate::{SqlRelationPredicateFact, SqlSelectFact};
pub(super) use exists::matching_row;
use exists::parts;
use sqlparser::ast::{
    BinaryOperator as Op, Expr, JoinConstraint, JoinOperator, Select, TableFactor, Value,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, PartialEq, Eq)]
pub struct JoinedGuard {
    pub source: String,
    pub foreign_column: String,
    pub joined_column: String,
    pub direct: Vec<String>,
    /// Each conjunct is a separate set of alternatives.
    pub conditions: Vec<Vec<Arm>>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Arm {
    pub other_lookup: bool,
    pub nulls: Vec<String>,
    pub labels: Vec<(String, Vec<String>)>,
}

// Keep scope positional. A CTE, derived table or nested join can change
// both the visible aliases and the mapping to physical columns.
pub(super) fn attach(
    select: &Select,
    ctes: &[String],
    facts: &mut [SqlRelationPredicateFact],
    nested: &mut [SqlSelectFact],
) {
    let [from] = select.from.as_slice() else {
        return;
    };
    if nested.is_empty()
        || from.joins.is_empty()
        || facts.len() != from.joins.len() + 1
        || from
            .joins
            .iter()
            .any(|j| !matches!(j.relation, TableFactor::Table { .. }))
    {
        return;
    }
    let Some((source, outer)) = table(&from.relation, ctes) else {
        return;
    };
    let filters = select
        .selection
        .iter()
        .flat_map(|e| parts(e, Op::And))
        .collect::<Vec<_>>();
    let mut lookups = BTreeMap::new();
    for (join, fact) in from.joins.iter().zip(&mut facts[1..]) {
        let (JoinOperator::Left(JoinConstraint::On(on))
        | JoinOperator::LeftOuter(JoinConstraint::On(on))) = &join.join_operator
        else {
            continue;
        };
        let Some((target, alias)) = table(&join.relation, ctes) else {
            continue;
        };
        let on = parts(on, Op::And);
        let Some((joined_column, foreign_column)) =
            on.iter().find_map(|term| equality(term, &alias, &outer))
        else {
            continue;
        };
        let mut key = Key {
            outer: &outer,
            alias: &alias,
            target: &target,
            joined: &joined_column,
            foreign: &foreign_column,
            share_source: true,
            ctes,
        };
        let mut positions = Vec::new();
        let mut conditions: Vec<_> = on
            .iter()
            .filter_map(|term| key.condition(term, &mut positions))
            .collect();
        // Extra ON filters can null-extend the joined alias while a WHERE
        // lookup through the source key still reads the rejected row.
        key.share_source = on.len() == 1;
        conditions.extend(
            filters
                .iter()
                .filter_map(|term| key.condition(term, &mut positions)),
        );
        if !conditions.is_empty() {
            let guard = Arc::new(JoinedGuard {
                source: source.clone(),
                foreign_column,
                joined_column,
                direct: fact
                    .null_columns
                    .iter()
                    .filter(|(_, proven)| *proven)
                    .map(|(test, _)| test.name.clone())
                    .collect(),
                conditions,
            });
            for position in positions {
                lookups.insert(position, Arc::clone(&guard));
            }
            fact.joined_guard = Some(guard);
        }
    }
    // Nested SELECTs are checked independently. Only the participating
    // lookups can use the joined row's proof, subject to catalog validation.
    for child in nested {
        if let (Some(guard), [relation]) = (
            lookups.remove(&child.sql_position),
            child.relations.as_mut_slice(),
        ) {
            relation.joined_guard = Some(guard);
        }
    }
}

fn table(factor: &TableFactor, ctes: &[String]) -> Option<(String, String)> {
    let TableFactor::Table {
        name,
        alias: Some(alias),
        args: None,
        ..
    } = factor
    else {
        return None;
    };
    let base = base_table(name, ctes)?;
    (alias.columns.is_empty() && crate::idents::catalog_object_name(name)? == base)
        .then(|| (base, ident_key(&alias.name)))
}

struct Key<'a> {
    outer: &'a str,
    alias: &'a str,
    target: &'a str,
    joined: &'a str,
    foreign: &'a str,
    share_source: bool,
    ctes: &'a [String],
}

fn labels(expr: &Expr, list: &[Expr], alias: &str) -> Option<(String, Vec<String>)> {
    let name = column(expr, alias)?;
    let values = list
        .iter()
        .map(|value| match unwrap_expr(value) {
            Expr::Value(v) => match &v.value {
                Value::SingleQuotedString(label) => Some(label.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Option<_>>()?;
    Some((name, values))
}

fn column(expr: &Expr, alias: &str) -> Option<String> {
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    let [owner, name] = parts.as_slice() else {
        return None;
    };
    (ident_key(owner) == alias).then(|| ident_key(name))
}

fn equality(expr: &Expr, a: &str, b: &str) -> Option<(String, String)> {
    let Expr::BinaryOp {
        left,
        op: Op::Eq,
        right,
    } = unwrap_expr(expr)
    else {
        return None;
    };
    column(left, a)
        .zip(column(right, b))
        .or_else(|| column(right, a).zip(column(left, b)))
}
