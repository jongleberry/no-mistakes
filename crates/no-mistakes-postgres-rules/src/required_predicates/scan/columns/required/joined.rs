use super::Proof;
use crate::column_check_constraints::check_expression;
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog, SqlRelationPredicateFact};
use no_mistakes_postgres_sql::idents::{catalog_object_name, ident_key, unwrap_expr};
use no_mistakes_postgres_sql::statements::joined_nulls::{Arm, JoinedGuard};
use sqlparser::ast::{BinaryOperator as Op, DataType, Expr, InTarget, Value};

pub(super) fn proof(
    relation: &SqlRelationPredicateFact,
    column: &str,
    catalog: Option<&SchemaCatalog>,
) -> Proof {
    let Some(guard) = &relation.joined_guard else {
        return Proof::Missing;
    };
    match catalog {
        Some(catalog) if proves(guard, relation, column, catalog) => Proof::Present,
        None if guard
            .conditions
            .iter()
            .any(|arms| needs_catalog(arms, column)) =>
        {
            Proof::NeedsCatalog
        }
        _ => Proof::Missing,
    }
}

// A missing catalog leaves only the distinct, guarded alternatives unresolved.
// A supplied catalog without the CHECK is evidence against this exemption.
fn needs_catalog(arms: &[Arm], column: &str) -> bool {
    let mut guarded = arms
        .iter()
        .enumerate()
        .filter(|(_, arm)| arm.nulls.iter().any(|name| name == column));
    let Some((index, live)) = guarded.next() else {
        return false;
    };
    if arms.len() < 2 || guarded.next().is_some() {
        return false;
    }
    live.labels.iter().any(|(name, allowed)| {
        arms.iter().enumerate().all(|(other_index, arm)| {
            index == other_index
                || (arm.other_lookup
                    && arm.labels.iter().any(|(other, values)| {
                        other == name && values.iter().all(|v| !allowed.contains(v))
                    }))
        })
    })
}

fn proves(
    guard: &JoinedGuard,
    relation: &SqlRelationPredicateFact,
    column: &str,
    catalog: &SchemaCatalog,
) -> bool {
    let (Some(target), Some(source)) = (
        catalog.proven_relation(&relation.table),
        catalog.proven_relation(&guard.source),
    ) else {
        return false;
    };
    let key = std::slice::from_ref(&guard.joined_column);
    if target.primary_key.as_deref() != Some(key)
        || !catalog.columns_pin_one_row(&relation.table, key)
        || catalog.has_descendants(&relation.table) != Some(false)
        || catalog.has_descendants(&guard.source) != Some(false)
        || !same_key_type(guard, target, source)
    {
        return false;
    }
    if guard.direct.iter().any(|name| name == column) {
        return true;
    }
    let checks = std::cell::OnceCell::new();
    let tests_column = |arm: &Arm| arm.nulls.iter().any(|name| name == column);
    let proven = |arm: &Arm| {
        tests_column(arm)
            || arm.labels.iter().any(|(name, values)| {
                let Some(data_type) = column_type(source, name) else {
                    return false;
                };
                let Some(kind) = catalog.enum_type_strict(data_type) else {
                    return false;
                };
                let checks = checks.get_or_init(|| {
                    source
                        .check_constraints
                        .iter()
                        .filter(|check| check.validated)
                        .filter_map(|check| check_expression(&check.definition))
                        .collect::<Vec<_>>()
                });
                values.iter().all(|value| {
                    let case = Case {
                        key: &guard.foreign_column,
                        name,
                        value,
                        data_type,
                    };
                    kind.values.contains(value) && checks.iter().any(|expr| case.excludes(expr))
                })
            })
    };
    guard
        .conditions
        .iter()
        .any(|arms| arms.iter().any(tests_column) && arms.iter().all(proven))
}

fn column_type<'a>(table: &'a CatalogTable, name: &str) -> Option<&'a str> {
    table
        .columns
        .iter()
        .find(|c| c.name == name && c.type_uncertainty.is_none())
        .map(|c| c.data_type.as_str())
}

// A coercion to a less precise type could match several distinct primary keys.
fn same_key_type(guard: &JoinedGuard, target: &CatalogTable, source: &CatalogTable) -> bool {
    let key = column_type(target, &guard.joined_column);
    matches!(key, Some("uuid" | "integer" | "smallint" | "bigint"))
        && key == column_type(source, &guard.foreign_column)
}

struct Case<'a> {
    key: &'a str,
    name: &'a str,
    value: &'a str,
    data_type: &'a str,
}

impl Case<'_> {
    // CHECK accepts UNKNOWN. Assuming a non-NULL join key and the branch's
    // known enum label, require FALSE, even for every alternative of an OR.
    fn excludes(&self, expr: &Expr) -> bool {
        match unwrap_expr(expr) {
            Expr::BinaryOp {
                left,
                op: Op::Or,
                right,
            } => self.excludes(left) && self.excludes(right),
            Expr::BinaryOp {
                left,
                op: Op::And,
                right,
            } => self.excludes(left) || self.excludes(right),
            Expr::IsNull(value) => named(value, self.key),
            Expr::BinaryOp {
                left,
                op: Op::Eq,
                right,
            } => named(left, self.name) && self.different(right),
            Expr::In {
                expr,
                target: InTarget::List(list),
                negated: false,
                ..
            } => named(expr, self.name) && list.iter().all(|item| self.different(item)),
            Expr::AnyOp {
                left,
                compare_op: Op::Eq,
                right,
                ..
            } => {
                named(left, self.name)
                    && matches!(unwrap_expr(right), Expr::Array(array)
                    if array.elem.iter().all(|item| self.different(item)))
            }
            _ => false,
        }
    }

    fn different(&self, expr: &Expr) -> bool {
        let expr = match unwrap_expr(expr) {
            Expr::Cast {
                expr,
                data_type: DataType::Custom(name, args),
                ..
            } if args.is_empty()
                && catalog_object_name(name).as_deref() == Some(self.data_type) =>
            {
                unwrap_expr(expr)
            }
            other => other,
        };
        matches!(expr, Expr::Value(v) if matches!(&v.value, Value::SingleQuotedString(label) if label != self.value))
    }
}

fn named(expr: &Expr, name: &str) -> bool {
    matches!(unwrap_expr(expr), Expr::Identifier(id) if ident_key(id) == name)
}
