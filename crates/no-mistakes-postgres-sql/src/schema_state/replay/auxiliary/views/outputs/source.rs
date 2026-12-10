use super::{Ctes, Output, OutputType};
use crate::idents::ident_key;
use crate::schema_state::SchemaState;
use sqlparser::ast::{Ident, TableFactor};

pub(super) struct Source {
    qualifier: Vec<String>,
    columns: Vec<Output>,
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
                    .map(|column| Output {
                        name: column.name.clone(),
                        kind: OutputType {
                            data_type: column.data_type.clone(),
                            enum_type: column.enum_type.clone(),
                        },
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
        Some(Self { qualifier, columns })
    }

    pub(super) fn column(&self, qualifier: &[Ident], name: &Ident) -> Option<&Output> {
        if !self
            .qualifier
            .ends_with(&qualifier.iter().map(ident_key).collect::<Vec<_>>())
        {
            return None;
        }
        let name = ident_key(name);
        let mut columns = self.columns.iter().filter(|column| column.name == name);
        let first = columns.next()?;
        columns.next().is_none().then_some(first)
    }
}
