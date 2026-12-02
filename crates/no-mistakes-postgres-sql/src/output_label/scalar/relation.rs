use super::{single_output, Ctes, SingleOutput};
use crate::idents::ident_key;
use sqlparser::ast::{ObjectName, Select, TableFactor, TableWithJoins};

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
        std::iter::successors(Some(ctes), |scope| scope.parent)
            .find_map(|scope| find_relation(scope.relations, &name).map(|factor| (factor, scope)))?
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
    let visible = Ctes {
        relations: &[],
        active: ctes.active,
        ..*owner
    };
    let (output, alias) = match relation {
        TableFactor::Derived {
            subquery, alias, ..
        } => (single_output(subquery, Some(&visible)), alias),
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

fn find_relation<'a>(chains: &'a [TableWithJoins], qualifier: &str) -> Option<&'a TableFactor> {
    chains
        .iter()
        .flat_map(|chain| {
            std::iter::once(&chain.relation).chain(chain.joins.iter().map(|join| &join.relation))
        })
        .find_map(|factor| match factor {
            TableFactor::Derived {
                alias: Some(alias), ..
            }
            | TableFactor::Function {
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
            } if ident_key(&alias.name) == qualifier => Some(factor),
            TableFactor::Table { name, alias, .. } => {
                let named = alias
                    .as_ref()
                    .map(|alias| &alias.name)
                    .or_else(|| name.0.last().and_then(|part| part.as_ident()));
                named
                    .is_some_and(|name| ident_key(name) == qualifier)
                    .then_some(factor)
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias: None,
            } => find_relation(std::slice::from_ref(table_with_joins), qualifier),
            _ => None,
        })
}
