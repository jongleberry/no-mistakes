use super::{local_relation_key, LocalScope, WildcardOwners};
use crate::{
    idents::{ident_key, relation_suffix_key},
    statement_facts::{SqlAliasedViewPeer, SqlSchemaQualifiedViewRead, SqlViewKeyCondition},
};
use sqlparser::ast::{Select, TableFactor, TableWithJoins};

#[derive(Clone)]
pub(super) struct CatalogInput {
    peer: SqlAliasedViewPeer,
    unqualified: bool,
}

impl CatalogInput {
    pub(super) fn new(factor: &TableFactor, is_cte: &dyn Fn(&str) -> bool) -> Option<Self> {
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
        if bare
            && name.0[0]
                .as_ident()
                .is_some_and(|ident| is_cte(&ident_key(ident)))
        {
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

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn enter_catalog_select(
        &mut self,
        select: &Select,
        is_cte: Option<&dyn Fn(&str) -> bool>,
    ) {
        self.enter_chains(&select.from, is_cte);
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
        is_cte: Option<&dyn Fn(&str) -> bool>,
    ) {
        let mut scope = LocalScope {
            has_inputs: !chains.is_empty(),
            ..LocalScope::default()
        };
        for chain in chains {
            scope.register_chain(chain, is_cte);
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
