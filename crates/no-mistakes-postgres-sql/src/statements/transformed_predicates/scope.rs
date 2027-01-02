use super::super::select::uses::scope::{self, BaseRel};
use super::super::{SqlCorrelation, SqlTransformedColumnProbeFact as Probe};
use crate::idents::{ident_key, object_name_identity, relation_part_key, relation_suffix_key};
use sqlparser::ast::{DataType, Expr, TableFactor, TableWithJoins};

pub(super) fn base_relations(tables: &[&TableWithJoins], ctes: &[String]) -> Vec<BaseRel> {
    let mut out = Vec::new();
    for table in tables {
        push_factor(&table.relation, ctes, &mut out);
        for join in &table.joins {
            push_factor(&join.relation, ctes, &mut out);
        }
    }
    out
}
pub(super) fn push_factor(factor: &TableFactor, ctes: &[String], out: &mut Vec<BaseRel>) {
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias: None,
    } = factor
    {
        out.extend(base_relations(&[table_with_joins], ctes));
        return;
    }
    let start = out.len();
    scope::push_factor(factor, ctes, out);
    if let TableFactor::Table { name, alias, .. } = factor {
        for relation in &mut out[start..] {
            relation.table = object_name_identity(name);
            relation.alias = alias
                .as_ref()
                .map(|alias| relation_part_key(&crate::idents::ident_key(&alias.name)));
        }
    }
    if let TableFactor::Table {
        args: Some(_),
        alias: Some(alias),
        ..
    } = factor
    {
        let fields: Vec<_> = alias
            .columns
            .iter()
            .filter(|field| matches!(field.data_type, Some(DataType::Uuid)))
            .map(|field| ident_key(&field.name))
            .collect();
        if !fields.is_empty() {
            out[start].declared_uuids = Some(fields.into());
        }
    }
    let unsafe_columns = match factor {
        TableFactor::Table { alias, args, .. } => {
            args.is_some()
                || alias
                    .as_ref()
                    .is_some_and(|alias| !alias.columns.is_empty())
        }
        TableFactor::NestedJoin { alias, .. } => alias.is_some(),
        _ => false,
    };
    if unsafe_columns {
        for relation in &mut out[start..] {
            relation.unknown = true;
        }
    }
}

pub(super) fn owner(
    relations: &[BaseRel],
    qualifier: Option<&str>,
) -> (String, Option<Vec<String>>) {
    let Some(qualifier) = qualifier else {
        return (
            String::new(),
            (!relations.iter().any(|rel| rel.unknown))
                .then(|| relations.iter().map(|rel| rel.table.clone()).collect()),
        );
    };
    let mut matches = relations
        .iter()
        .filter(|rel| matches_qualifier(rel, qualifier));
    match (matches.next(), matches.next()) {
        (Some(relation), None) if !relation.unknown => {
            (relation.table.clone(), Some(vec![relation.table.clone()]))
        }
        _ => (String::new(), None),
    }
}

pub(super) fn qualifier(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Nested(expr) => qualifier(expr),
        Expr::CompoundIdentifier(parts) => Some(
            parts[..parts.len() - 1]
                .iter()
                .map(|part| relation_part_key(&ident_key(part)))
                .collect::<Vec<_>>()
                .join("."),
        ),
        _ => None,
    }
}

pub(super) fn matches_qualifier(relation: &BaseRel, qualifier: &str) -> bool {
    relation.alias.as_deref().map_or_else(
        || relation.table == qualifier || relation_suffix_key(&relation.table) == qualifier,
        |alias| alias == qualifier,
    )
}

pub(super) fn outer_column(
    expr: &Expr,
    local: &[BaseRel],
    outer: &[BaseRel],
    positions: super::super::value::PlaceholderPositions<'_>,
) -> bool {
    matches!(
        correlation(expr, local, outer, positions),
        Some(SqlCorrelation::Column(_))
    )
}

pub(super) fn correlation(
    expr: &Expr,
    local: &[BaseRel],
    outer: &[BaseRel],
    positions: super::super::value::PlaceholderPositions<'_>,
) -> Option<SqlCorrelation> {
    // An opaque intervening source can shadow a more distant table.
    if outer.is_empty() || outer.iter().any(|r| r.unknown && r.alias.is_none()) {
        return None;
    }
    let (_, column) = super::super::select::uses::columns::bare(expr, positions)?;
    let name = qualifier(expr)?;
    if local
        .iter()
        .any(|r| (r.unknown && r.alias.is_none()) || matches_qualifier(r, &name))
    {
        return None;
    }
    let mut candidates = outer.iter().filter(|r| matches_qualifier(r, &name));
    let relation = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    if relation.unknown {
        return relation
            .declared_uuids
            .as_ref()?
            .contains(&column)
            .then_some(SqlCorrelation::DeclaredUuid);
    }
    Some(SqlCorrelation::Column(Probe {
        table: relation.table.clone(),
        column,
        candidate_tables: None,
    }))
}
