use super::{local_relation_key, LocalScope, WildcardOwners};
use crate::{
    idents::{ident_key, relation_suffix_key},
    statement_facts::{SqlAliasedViewPeer, SqlSchemaQualifiedViewRead, SqlViewKeyCondition},
    statements::keyed_lookups::query::cte_scope::{CteEntry, CteResolver},
};
use sqlparser::ast::{Select, TableFactor, TableWithJoins};

#[derive(Clone)]
pub(super) struct CatalogInput {
    peer: SqlAliasedViewPeer,
    unqualified: bool,
}

impl CatalogInput {
    pub(super) fn new(factor: &TableFactor, ctes: &dyn CteResolver) -> Option<Self> {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = factor
        else {
            return None;
        };
        let bare = name.0.len() == 1;
        let relation = local_relation_key(name);
        if visible_cte(factor, ctes).is_some() {
            return None;
        }
        Some(Self {
            peer: SqlAliasedViewPeer {
                relation,
                column_aliases: alias
                    .iter()
                    .flat_map(|alias| &alias.columns)
                    .map(|column| ident_key(&column.name))
                    .collect(),
            },
            unqualified: bare && alias.is_none(),
        })
    }
}

pub(super) fn visible_cte<'a>(
    factor: &TableFactor,
    ctes: &'a dyn CteResolver,
) -> Option<&'a CteEntry> {
    let TableFactor::Table {
        name, args: None, ..
    } = factor
    else {
        return None;
    };
    let [part] = name.0.as_slice() else {
        return None;
    };
    ctes.resolve(&ident_key(part.as_ident()?))
}

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn enter_catalog_select(
        &mut self,
        select: &Select,
        ctes: Option<&dyn CteResolver>,
    ) {
        self.enter_chains(&select.from, ctes);
    }

    pub(in crate::statements::keyed_lookups) fn missing_columns(
        &self,
        column: &str,
    ) -> Vec<SqlViewKeyCondition> {
        missing_columns(self.local.iter(), column)
    }

    pub(in crate::statements::keyed_lookups) fn current_missing_columns(
        &self,
        column: &str,
    ) -> Vec<SqlViewKeyCondition> {
        missing_columns(self.local.last(), column)
    }

    pub(in crate::statements::keyed_lookups) fn missing_qualifier(
        &self,
        qualifier: &str,
    ) -> Vec<SqlViewKeyCondition> {
        let short = relation_suffix_key(qualifier);
        if short != qualifier
            && self
                .local
                .iter()
                .flat_map(|scope| &scope.inputs.catalog)
                .any(|input| input.unqualified && input.peer.relation == short)
        {
            vec![SqlViewKeyCondition::Schema(SqlSchemaQualifiedViewRead {
                relation: qualifier.to_owned(),
                matches_default_schema: false,
            })]
        } else {
            Vec::new()
        }
    }

    pub(super) fn enter_chains(
        &mut self,
        chains: &[TableWithJoins],
        ctes: Option<&dyn CteResolver>,
    ) {
        let mut scope = LocalScope::default();
        for chain in chains {
            scope.register_chain(chain, ctes);
        }
        self.local.push(scope);
    }
}

fn missing_columns<'a>(
    scopes: impl IntoIterator<Item = &'a LocalScope>,
    column: &str,
) -> Vec<SqlViewKeyCondition> {
    scopes
        .into_iter()
        .flat_map(|scope| &scope.inputs.catalog)
        .map(|input| SqlViewKeyCondition::Column {
            peer: input.peer.clone(),
            column: column.to_owned(),
            present: false,
        })
        .collect()
}
