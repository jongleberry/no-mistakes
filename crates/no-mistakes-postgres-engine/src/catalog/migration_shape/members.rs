use super::{
    pg_quote_ident, CatalogObjectRef, Category, MigrationLocations, SchemaProvenance, SchemaState,
};

impl MigrationLocations {
    pub(super) fn add(&mut self, object: CatalogObjectRef, provenance: &SchemaProvenance) {
        self.objects
            .entry(object.to_string())
            .or_insert_with(|| provenance.clone());
    }

    pub(super) fn add_members(&mut self, state: &SchemaState, key: &(String, String), table: &str) {
        let relation = &state.relations[key];
        for column in &relation.columns {
            self.add(
                CatalogObjectRef::Column {
                    table: table.into(),
                    column: column.name.clone(),
                },
                &column.provenance,
            );
        }
        for index in relation.indexes.values() {
            self.add(
                CatalogObjectRef::Index {
                    table: table.into(),
                    index: pg_quote_ident(&index.name),
                },
                &index.provenance,
            );
        }
        for (name, trigger) in &relation.triggers {
            self.add(
                CatalogObjectRef::Trigger {
                    table: table.into(),
                    trigger: pg_quote_ident(name),
                },
                &trigger.provenance,
            );
        }
        for (name, provenance) in relation
            .primary_key
            .iter()
            .map(|key| (&key.name, &key.provenance))
            .chain(
                relation
                    .foreign_keys
                    .values()
                    .map(|key| (&key.name, &key.provenance)),
            )
            .chain(
                relation
                    .check_constraints
                    .values()
                    .map(|key| (&key.name, &key.provenance)),
            )
            .chain(
                relation
                    .unique_constraints
                    .values()
                    .map(|key| (&key.name, &key.provenance)),
            )
        {
            self.add(
                CatalogObjectRef::Constraint {
                    table: table.into(),
                    name: pg_quote_ident(name),
                },
                provenance,
            );
        }
    }

    pub(super) fn add_supplement_members(
        &mut self,
        table: &crate::catalog::CatalogTable,
        category: Category,
        origin: &SchemaProvenance,
    ) {
        let name = &table.name;
        match category {
            Category::Columns => {
                for column in &table.columns {
                    self.add(
                        CatalogObjectRef::Column {
                            table: name.clone(),
                            column: column.name.clone(),
                        },
                        origin,
                    );
                }
            }
            Category::Constraints => {
                for constraint in table
                    .foreign_keys
                    .iter()
                    .map(|key| &key.name)
                    .chain(table.check_constraints.iter().map(|key| &key.name))
                    .chain(table.unique_constraints.iter().map(|key| &key.name))
                    .chain(
                        table
                            .indexes
                            .iter()
                            .filter(|index| index.primary)
                            .map(|index| &index.name),
                    )
                {
                    self.add(
                        CatalogObjectRef::Constraint {
                            table: name.clone(),
                            name: constraint.clone(),
                        },
                        origin,
                    );
                }
            }
            Category::Triggers => {
                for trigger in &table.triggers {
                    self.add(
                        CatalogObjectRef::Trigger {
                            table: name.clone(),
                            trigger: trigger.name.clone(),
                        },
                        origin,
                    );
                }
            }
            Category::Indexes => {
                for index in &table.indexes {
                    self.add(
                        CatalogObjectRef::Index {
                            table: name.clone(),
                            index: index.name.clone(),
                        },
                        origin,
                    );
                }
            }
            Category::Partitions
            | Category::Rls
            | Category::TableComments
            | Category::ColumnComments => {}
        }
    }
}
