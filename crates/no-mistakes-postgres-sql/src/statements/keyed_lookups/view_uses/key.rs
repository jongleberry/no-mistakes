use crate::fx::FxHashSet;
use crate::idents::{
    function_arg_expr, ident_key, object_name_ident, relation_suffix_key, unwrap_expr,
};
use crate::statement_facts::{SqlBareViewRowRead, SqlQualifiedViewKey, SqlSchemaQualifiedViewRead};
use crate::statements::keyed_lookups::table::column_reference;
use sqlparser::ast::{BinaryOperator, Expr, JoinConstraint};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum KeyProof {
    #[default]
    None,
    Bare,
    Qualified,
}

pub(super) struct KeyTarget<'a> {
    pub(super) qualifiers: &'a [&'a str],
    pub(super) unaliased: Option<&'a str>,
    pub(super) allow_bare: bool,
    pub(super) depends_on_view:
        &'a dyn Fn(&str, &str, &mut Vec<SqlSchemaQualifiedViewRead>) -> bool,
    pub(super) has_qualified_peer: &'a dyn Fn(&str) -> bool,
}

#[derive(Default)]
pub(super) struct PredicateProof {
    pub(super) key: KeyProof,
    pub(super) conditional: Vec<(KeyProof, KeyConditions)>,
}

#[derive(Default)]
pub(super) struct KeyConditions {
    pub(super) peer_relations: Vec<String>,
    pub(super) schema_dependencies: Vec<SqlSchemaQualifiedViewRead>,
}

impl KeyConditions {
    pub(super) fn into_fact(self, bare_id: Option<SqlBareViewRowRead>) -> SqlQualifiedViewKey {
        SqlQualifiedViewKey {
            peer_relations: self.peer_relations,
            schema_dependencies: self.schema_dependencies,
            bare_id,
        }
    }
}

pub(super) fn proof(
    predicate: &Expr,
    target: &KeyTarget<'_>,
    out: &mut FxHashSet<*const Expr>,
) -> PredicateProof {
    let mut found = PredicateProof::default();
    record(predicate, target, out, &mut found);
    found
}

fn record(
    predicate: &Expr,
    target: &KeyTarget<'_>,
    out: &mut FxHashSet<*const Expr>,
    found: &mut PredicateProof,
) {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(predicate) else {
        return;
    };
    match op {
        BinaryOperator::And => {
            record(left, target, out, found);
            record(right, target, out, found);
        }
        BinaryOperator::Eq => {
            if let Some((column, conditions)) =
                id_side(left, right, target).or_else(|| id_side(right, left, target))
            {
                out.insert(std::ptr::from_ref(column));
                let key = if matches!(column, Expr::Identifier(_)) {
                    KeyProof::Bare
                } else {
                    KeyProof::Qualified
                };
                if conditions.peer_relations.is_empty() && conditions.schema_dependencies.is_empty()
                {
                    found.key = found.key.max(key);
                } else {
                    found.conditional.push((key, conditions));
                }
            }
        }
        _ => {}
    }
}

fn id_side<'a>(
    value: &'a Expr,
    key: &Expr,
    target: &KeyTarget<'_>,
) -> Option<(&'a Expr, KeyConditions)> {
    let value = unwrap_expr(value);
    let view_id = match value {
        Expr::Identifier(column) => target.allow_bare && ident_key(column) == "id",
        Expr::CompoundIdentifier(parts) => {
            column_reference(parts).is_some_and(|(column, qualifier)| {
                ident_key(column) == "id" && target.qualifiers.contains(&qualifier.as_str())
            })
        }
        _ => false,
    };
    let mut conditions = KeyConditions::default();
    (view_id && independent_key(key, target, &mut conditions)).then_some((value, conditions))
}

fn independent_key(key: &Expr, target: &KeyTarget<'_>, conditions: &mut KeyConditions) -> bool {
    match unwrap_expr(key) {
        Expr::CompoundIdentifier(parts) => {
            let Some((column, qualified)) = column_reference(parts) else {
                return false;
            };
            if target.qualifiers.contains(&qualified.as_str())
                || (target.depends_on_view)(
                    &qualified,
                    &ident_key(column),
                    &mut conditions.schema_dependencies,
                )
            {
                return false;
            }
            if target.unaliased == Some(relation_suffix_key(&qualified)) {
                if !(target.has_qualified_peer)(&qualified) {
                    return false;
                }
                conditions.peer_relations.push(qualified);
            }
            true
        }
        Expr::Cast { expr, .. }
        | Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus | sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => independent_key(expr, target, conditions),
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Plus
                | BinaryOperator::Minus
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Modulo
                | BinaryOperator::PGExp,
            right,
        } => {
            independent_key(left, target, conditions) && independent_key(right, target, conditions)
        }
        Expr::Function(function) => super::super::function_clauses::coalesce_arguments(function)
            .is_some_and(|args| {
                args.iter().all(|arg| {
                    function_arg_expr(arg)
                        .is_some_and(|expr| independent_key(expr, target, conditions))
                })
            }),
        Expr::TypedString(typed) => !matches!(typed.value.value, sqlparser::ast::Value::Null),
        Expr::Value(key) => !matches!(key.value, sqlparser::ast::Value::Null),
        _ => false,
    }
}

pub(super) fn using_columns(
    constraint: Option<&JoinConstraint>,
) -> impl Iterator<Item = String> + '_ {
    match constraint {
        Some(JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _)) => {
            columns.as_slice()
        }
        _ => &[],
    }
    .iter()
    .filter_map(object_name_ident)
    .map(ident_key)
}
