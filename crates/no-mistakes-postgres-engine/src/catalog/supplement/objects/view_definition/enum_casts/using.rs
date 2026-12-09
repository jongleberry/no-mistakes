use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{JoinConstraint, ObjectName, Select, TableFactor};
use std::collections::BTreeSet;

pub(super) type UsingKey = (String, String, String);

pub(super) fn using_constraints(select: &Select) -> BTreeSet<UsingKey> {
    let mut constraints = BTreeSet::new();
    let mut visible = Vec::new();
    for table in &select.from {
        visible.extend(binding_names(&table.relation));
        for join in &table.joins {
            let right = binding_names(&join.relation);
            let columns = match join_constraint(&join.join_operator) {
                Some(JoinConstraint::Using(columns))
                | Some(JoinConstraint::UsingAlias(columns, _)) => {
                    columns.iter().filter_map(using_column).collect::<Vec<_>>()
                }
                _ => Vec::new(),
            };
            for column in columns {
                for left in &visible {
                    for right in &right {
                        constraints.insert(using_key(left, right, &column));
                    }
                }
            }
            visible.extend(right);
        }
    }
    constraints
}

fn join_constraint(operator: &sqlparser::ast::JoinOperator) -> Option<&JoinConstraint> {
    use sqlparser::ast::JoinOperator as Op;
    match operator {
        Op::Join(constraint)
        | Op::Inner(constraint)
        | Op::Left(constraint)
        | Op::LeftOuter(constraint)
        | Op::Right(constraint)
        | Op::RightOuter(constraint)
        | Op::FullOuter(constraint) => Some(constraint),
        _ => None,
    }
}

fn binding_names(factor: &TableFactor) -> Vec<String> {
    match factor {
        TableFactor::Table { name, alias, .. } => alias
            .as_ref()
            .map(|alias| ident_key(&alias.name))
            .or_else(|| {
                name.0
                    .last()
                    .and_then(|part| part.as_ident())
                    .map(ident_key)
            })
            .into_iter()
            .collect(),
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => binding_names(&table_with_joins.relation),
        _ => Vec::new(),
    }
}

fn using_column(name: &ObjectName) -> Option<String> {
    let mut parts = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key));
    let column = parts.next()?;
    parts.next().is_none().then_some(column)
}

fn using_key(left: &str, right: &str, column: &str) -> UsingKey {
    let (left, right) = if left <= right {
        (left.to_string(), right.to_string())
    } else {
        (right.to_string(), left.to_string())
    };
    (left, right, column.to_string())
}
