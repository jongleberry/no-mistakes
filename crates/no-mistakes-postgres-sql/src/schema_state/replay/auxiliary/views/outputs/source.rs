use super::{OutputType, Projected};
use crate::idents::ident_key;
use crate::schema_state::SchemaState;
use sqlparser::ast::{Ident, TableFactor};
use std::collections::{btree_map::Entry, BTreeMap};

#[derive(Default)]
pub(super) struct Ctes<'a> {
    pub(super) parent: Option<&'a Ctes<'a>>,
    pub(super) local: BTreeMap<String, Vec<Projected>>,
}

impl Ctes<'_> {
    fn get(&self, name: &str) -> Option<&[Projected]> {
        self.local
            .get(name)
            .map(Vec::as_slice)
            .or_else(|| self.parent?.get(name))
    }
}

pub(super) struct Source {
    qualifier: Vec<String>,
    columns: BTreeMap<String, Option<Projected>>,
}

impl Source {
    pub(super) fn resolve(
        state: &SchemaState,
        ctes: &Ctes<'_>,
        factor: &TableFactor,
    ) -> Option<Self> {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = factor
        else {
            return None;
        };
        let mut qualifier = name
            .0
            .iter()
            .map(|part| part.as_ident().map(ident_key))
            .collect::<Option<Vec<_>>>()?;
        let mut columns = match qualifier.as_slice() {
            [name] => ctes.get(name)?.to_vec(),
            [schema, name] => {
                let relation = state.relations.get(&(schema.clone(), name.clone()))?;
                if !relation.coverage.columns.is_proven()
                    || relation
                        .view
                        .as_ref()
                        .is_some_and(|view| !view.has_proven_definition())
                {
                    return None;
                }
                relation
                    .columns
                    .iter()
                    .map(|column| Projected {
                        name: column.name.clone(),
                        kind: Some(OutputType {
                            statement_step: column.statement_step,
                            data_type: column.data_type.clone(),
                            catalog_array: column.catalog_array.clone(),
                            enum_type: column.enum_type.clone(),
                            domain_type: column.domain_type.clone(),
                            type_uncertainty: column.type_uncertainty.clone(),
                        }),
                    })
                    .collect()
            }
            _ => return None,
        };
        if let Some(alias) = alias {
            qualifier = vec![ident_key(&alias.name)];
            for (column, alias) in columns.iter_mut().zip(&alias.columns) {
                column.name = ident_key(&alias.name);
            }
        }
        let mut by_name = BTreeMap::new();
        for column in columns {
            match by_name.entry(column.name.clone()) {
                Entry::Vacant(entry) => {
                    entry.insert(Some(column));
                }
                Entry::Occupied(mut entry) => *entry.get_mut() = None,
            }
        }
        Some(Self {
            qualifier,
            columns: by_name,
        })
    }

    pub(super) fn column(&self, qualifier: &[Ident], name: &Ident) -> Option<&Projected> {
        if !self
            .qualifier
            .ends_with(&qualifier.iter().map(ident_key).collect::<Vec<_>>())
        {
            return None;
        }
        self.columns.get(&ident_key(name))?.as_ref()
    }
}
