use super::super::super::predicates::base_table;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{TableFactor, TableWithJoins};

#[derive(Clone)]
pub(in crate::statements) struct BaseRel {
    pub(in crate::statements) table: String,
    pub(in crate::statements) alias: Option<String>,
    pub(in crate::statements) unknown: bool,
    /// Explicit UUID fields of a record source visible to a lateral predicate.
    pub(in crate::statements) declared_uuids: Option<std::sync::Arc<[String]>>,
}

pub(in crate::statements) fn base_relations(
    from: &[TableWithJoins],
    ctes: &[String],
) -> Vec<BaseRel> {
    let mut rels = Vec::new();
    for table in from {
        push_factor(&table.relation, ctes, &mut rels);
        for join in &table.joins {
            push_factor(&join.relation, ctes, &mut rels);
        }
    }
    rels
}

pub(in crate::statements) fn push_factor(
    factor: &TableFactor,
    ctes: &[String],
    rels: &mut Vec<BaseRel>,
) {
    match factor {
        TableFactor::Table { name, alias, .. } => {
            let Some(_) = base_table(name, ctes) else {
                rels.push(BaseRel {
                    table: String::new(),
                    alias: None,
                    unknown: true,
                    declared_uuids: None,
                });
                return;
            };
            rels.push(BaseRel {
                table: object_name_identity(name),
                unknown: false,
                declared_uuids: None,
                alias: alias
                    .as_ref()
                    .map(|alias| relation_part_key(&ident_key(&alias.name))),
            });
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => rels.extend(base_relations(std::slice::from_ref(table_with_joins), ctes)),
        _ => rels.push(BaseRel {
            table: String::new(),
            alias: None,
            unknown: true,
            declared_uuids: None,
        }),
    }
}
