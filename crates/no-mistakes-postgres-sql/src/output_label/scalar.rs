use super::output_label;
use crate::idents::ident_key;
use sqlparser::ast::{
    ObjectName, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
    TableWithJoins,
};

pub(super) fn scalar_subquery(query: &Query) -> Option<(String, bool)> {
    let SingleOutput::Named(label) = single_output(query)? else {
        return None;
    };
    Some((label, true))
}

enum SingleOutput {
    Named(String),
    Unnamed,
}

fn single_output(query: &Query) -> Option<SingleOutput> {
    let body = leftmost_output(&query.body);
    if let SetExpr::Values(values) = body {
        return values
            .rows
            .first()
            .is_some_and(|row| row.len() == 1)
            .then(|| SingleOutput::Named("column1".to_owned()));
    }
    let select = body.as_select()?;
    match select.projection.as_slice() {
        [SelectItem::ExprWithAlias { alias, .. }] => Some(SingleOutput::Named(ident_key(alias))),
        [SelectItem::UnnamedExpr(expr)] => Some(
            output_label(expr).map_or(SingleOutput::Unnamed, |(name, _)| SingleOutput::Named(name)),
        ),
        [SelectItem::Wildcard(options)] if *options == Default::default() => {
            single_derived_label(select, None)
        }
        [SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::ObjectName(name),
            options,
        )] if *options == Default::default() => single_derived_label(select, Some(name)),
        _ => None,
    }
}

fn single_derived_label(select: &Select, qualifier: Option<&ObjectName>) -> Option<SingleOutput> {
    let relation = if let Some(qualifier) = qualifier {
        let [part] = qualifier.0.as_slice() else {
            return None;
        };
        find_derived(&select.from, &ident_key(part.as_ident()?))?
    } else {
        let [TableWithJoins { relation, joins }] = select.from.as_slice() else {
            return None;
        };
        if !joins.is_empty() {
            return None;
        }
        relation
    };
    let TableFactor::Derived {
        subquery, alias, ..
    } = relation
    else {
        return None;
    };
    let output = single_output(subquery)?;
    Some(
        alias
            .as_ref()
            .and_then(|alias| alias.columns.first())
            .map_or(output, |column| {
                SingleOutput::Named(ident_key(&column.name))
            }),
    )
}

fn find_derived<'a>(chains: &'a [TableWithJoins], qualifier: &str) -> Option<&'a TableFactor> {
    chains
        .iter()
        .flat_map(|chain| {
            std::iter::once(&chain.relation).chain(chain.joins.iter().map(|join| &join.relation))
        })
        .find_map(|factor| match factor {
            TableFactor::Derived {
                alias: Some(alias), ..
            } if ident_key(&alias.name) == qualifier => Some(factor),
            TableFactor::NestedJoin {
                table_with_joins,
                alias: None,
            } => find_derived(std::slice::from_ref(table_with_joins), qualifier),
            _ => None,
        })
}

pub(crate) fn leftmost_output(mut body: &SetExpr) -> &SetExpr {
    loop {
        match body {
            SetExpr::Query(query) => body = &query.body,
            SetExpr::SetOperation { left, .. } => body = left,
            _ => return body,
        }
    }
}
