//! Evidence for IS NULL on the nullable side of a direct LEFT JOIN.
mod exists;
use super::predicates::base_table;
use crate::idents::{ident_key, unwrap_expr};
use crate::SqlRelationPredicateFact;
pub(super) use exists::matching_row;
use exists::parts;
use sqlparser::ast::{
    BinaryOperator as Op, Expr, InTarget, JoinConstraint, JoinOperator, Select, TableFactor, Value,
};

#[derive(Clone, PartialEq, Eq)]
pub struct JoinedGuard {
    pub source: String,
    pub foreign_column: String,
    pub joined_column: String,
    pub arms: Vec<Arm>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Arm {
    pub other_lookup: bool,
    pub nulls: Vec<String>,
    pub labels: Vec<(String, Vec<String>)>,
}

// Keep scope positional. A CTE, derived table or nested join can change
// both the visible aliases and the mapping to physical columns.
pub(super) fn attach(select: &Select, ctes: &[String], facts: &mut [SqlRelationPredicateFact]) {
    let ([from], Some(filter)) = (select.from.as_slice(), &select.selection) else {
        return;
    };
    if from.joins.is_empty()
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
    let filters: Vec<_> = parts(filter, Op::And)
        .into_iter()
        .filter(|term| {
            matches!(
                term,
                Expr::Exists { negated: false, .. } | Expr::BinaryOp { op: Op::Or, .. }
            )
        })
        .collect();
    if filters.is_empty() {
        return;
    }
    for (join, fact) in from.joins.iter().zip(&mut facts[1..]) {
        let (JoinOperator::Left(JoinConstraint::On(on))
        | JoinOperator::LeftOuter(JoinConstraint::On(on))) = &join.join_operator
        else {
            continue;
        };
        let Some((target, alias)) = table(&join.relation, ctes) else {
            continue;
        };
        let Some((joined_column, foreign_column)) = equality(on, &alias, &outer) else {
            continue;
        };
        let key = Key {
            outer: &outer,
            target: &target,
            joined: &joined_column,
            foreign: &foreign_column,
            ctes,
        };
        for term in &filters {
            let arms: Vec<_> = parts(term, Op::Or)
                .into_iter()
                .map(|arm| key.arm(arm))
                .collect();
            if arms.iter().any(|arm| !arm.nulls.is_empty()) {
                fact.joined_guard = Some(Box::new(JoinedGuard {
                    source: source.clone(),
                    foreign_column,
                    joined_column,
                    arms,
                }));
                break;
            }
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
    target: &'a str,
    joined: &'a str,
    foreign: &'a str,
    ctes: &'a [String],
}

impl Key<'_> {
    fn arm(&self, expr: &Expr) -> Arm {
        let mut arm = Arm {
            other_lookup: false,
            nulls: Vec::new(),
            labels: Vec::new(),
        };
        for term in parts(expr, Op::And) {
            match term {
                Expr::Exists {
                    subquery,
                    negated: false,
                } => {
                    arm.other_lookup |= self.other_lookup(subquery);
                    arm.nulls.extend(self.nulls(subquery));
                }
                Expr::BinaryOp {
                    left,
                    op: Op::Eq,
                    right,
                } => arm.labels.extend(labels(
                    left,
                    std::slice::from_ref(right.as_ref()),
                    self.outer,
                )),
                Expr::In {
                    expr,
                    target: InTarget::List(values),
                    negated: false,
                    ..
                } => arm.labels.extend(labels(expr, values, self.outer)),
                _ => {}
            }
        }
        arm
    }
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
