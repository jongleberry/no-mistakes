mod joins;

use super::{ctes::LayoutKey, single_output, Ctes, SingleOutput};
use crate::idents::ident_key;
pub(super) use joins::query_columns;
use sqlparser::ast::{JoinConstraint, ObjectName, Select, TableFactor, TableWithJoins};
use std::ops::ControlFlow;

pub(super) fn single_relation_label(
    select: &Select,
    qualifier: Option<&ObjectName>,
    ctes: &Ctes<'_>,
) -> Option<SingleOutput> {
    let (relation, owner) = if let Some(qualifier) = qualifier {
        let [part] = qualifier.0.as_slice() else {
            return None;
        };
        let name = ident_key(part.as_ident()?);
        let binding = std::iter::successors(Some(ctes), |scope| scope.parent)
            .find_map(|scope| find_relation(scope, &name).map(|factor| (factor, scope)));
        let Some(binding) = binding else {
            return (ctes.external?)(&name).map(SingleOutput::Named);
        };
        let (relation, scope) = binding;
        match relation {
            Relation::Factor(relation) => (relation, scope),
            Relation::Using(columns) => {
                let [column] = columns else {
                    return None;
                };
                let [part] = column.0.as_slice() else {
                    return None;
                };
                return Some(SingleOutput::Named(ident_key(part.as_ident()?)));
            }
        }
    } else {
        let [TableWithJoins { relation, joins }] = select.from.as_slice() else {
            return None;
        };
        if !joins.is_empty() {
            return None;
        }
        (relation, ctes)
    };
    if let Some(columns) = crate::statements::table_function::scalar_factor_columns(relation) {
        let [name] = columns.try_into().ok()?;
        return Some(SingleOutput::Named(name));
    }
    let has_prefix = matches!(
        relation,
        TableFactor::Derived { lateral: true, .. } | TableFactor::NestedJoin { .. }
    );
    let visible = owner.relation_prefix(relation, has_prefix, ctes.active);
    let (output, alias) = match relation {
        TableFactor::Derived {
            subquery, alias, ..
        } => (
            visible.cache.infer(
                &visible.cache.output,
                LayoutKey::derived(relation, &visible),
                || single_output(subquery, Some(&visible)),
            ),
            alias,
        ),
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            let [part] = name.0.as_slice() else {
                return None;
            };
            (visible.output(&ident_key(part.as_ident()?)), alias)
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => (
            joins::nested_join_output(table_with_joins, &visible, alias.as_ref()),
            alias,
        ),
        _ => return None,
    };
    output.map(|output| renamed(output, alias.as_ref()))
}

pub(super) fn renamed(
    output: SingleOutput,
    alias: Option<&sqlparser::ast::TableAlias>,
) -> SingleOutput {
    alias
        .and_then(|alias| alias.columns.first())
        .map_or(output, |column| {
            SingleOutput::Named(ident_key(&column.name))
        })
}

enum Relation<'a> {
    Factor(&'a TableFactor),
    Using(&'a [ObjectName]),
}

fn find_relation<'a>(scope: &Ctes<'a>, qualifier: &str) -> Option<Relation<'a>> {
    match find_before(scope.relations, qualifier, scope.before) {
        ControlFlow::Break(found) => found,
        ControlFlow::Continue(()) => None,
    }
}

fn find_before<'a>(
    chains: &'a [TableWithJoins],
    qualifier: &str,
    before: Option<&TableFactor>,
) -> ControlFlow<Option<Relation<'a>>> {
    for chain in chains {
        find_factor(&chain.relation, qualifier, before)?;
        for join in &chain.joins {
            find_factor(&join.relation, qualifier, before)?;
            if let Some(JoinConstraint::UsingAlias(columns, alias)) =
                crate::statements::join_constraint(&join.join_operator)
            {
                if ident_key(alias) == qualifier {
                    return ControlFlow::Break(Some(Relation::Using(columns)));
                }
            }
        }
    }
    ControlFlow::Continue(())
}

fn find_factor<'a>(
    factor: &'a TableFactor,
    qualifier: &str,
    before: Option<&TableFactor>,
) -> ControlFlow<Option<Relation<'a>>> {
    if before.is_some_and(|before| std::ptr::eq(before, factor)) {
        return ControlFlow::Break(None);
    }
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias,
    } = factor
    {
        if alias.is_none() || before.is_some_and(|before| contains_factor(table_with_joins, before))
        {
            return find_before(std::slice::from_ref(table_with_joins), qualifier, before);
        }
    }
    if binds_qualifier(factor, qualifier) {
        return ControlFlow::Break(Some(Relation::Factor(factor)));
    }
    ControlFlow::Continue(())
}

fn contains_factor(table: &TableWithJoins, target: &TableFactor) -> bool {
    std::iter::once(&table.relation)
        .chain(table.joins.iter().map(|join| &join.relation))
        .any(|factor| {
            std::ptr::eq(factor, target)
                || matches!(factor, TableFactor::NestedJoin { table_with_joins, .. }
                    if contains_factor(table_with_joins, target))
        })
}

fn binds_qualifier(factor: &TableFactor, qualifier: &str) -> bool {
    match factor {
        TableFactor::Derived {
            alias: Some(alias), ..
        }
        | TableFactor::TableFunction {
            alias: Some(alias), ..
        }
        | TableFactor::UNNEST {
            alias: Some(alias), ..
        }
        | TableFactor::XmlTable {
            alias: Some(alias), ..
        }
        | TableFactor::JsonTable {
            alias: Some(alias), ..
        }
        | TableFactor::NestedJoin {
            alias: Some(alias), ..
        } => ident_key(&alias.name) == qualifier,
        TableFactor::UNNEST { alias: None, .. } => qualifier == "unnest",
        TableFactor::XmlTable { alias: None, .. } => qualifier == "xmltable",
        TableFactor::JsonTable { alias: None, .. } => qualifier == "json_table",
        TableFactor::Table { name, alias, .. } | TableFactor::Function { name, alias, .. } => {
            let named = alias
                .as_ref()
                .map(|alias| &alias.name)
                .or_else(|| name.0.last().and_then(|part| part.as_ident()));
            named.is_some_and(|name| ident_key(name) == qualifier)
        }
        _ => false,
    }
}
