use super::{fallback, names, CatalogTable, SchemaCatalog};

impl SchemaCatalog {
    /// The table a SQL name refers to: its exact key, or the one table whose bare name it is.
    /// A name that spells a schema reaches a bare-keyed table only when it is this catalog's
    /// schema; `audit.accounts` is not the `accounts` of the catalog for `public`.
    pub fn relation(&self, name: &str) -> Option<&CatalogTable> {
        self.relation_evidence(name)
            .filter(|table| !self.is_proof_only_table(&table.name))
    }

    pub(super) fn relation_evidence(&self, name: &str) -> Option<&CatalogTable> {
        let normalized = names::normalize_table_name(name);
        if let Some(table) = self.model_tables.get(&normalized) {
            return Some(table);
        }
        // Names are split quote-aware: `public."audit.log"` has a schema and one bare name.
        let (qualifier, bare) = names::split_name(name);
        if qualifier.as_deref() == Some("pg_catalog")
            && self.schema.as_deref() != Some("pg_catalog")
        {
            return None;
        }
        if let (Some(qualifier), Some(own)) = (&qualifier, &self.schema) {
            if qualifier != own {
                return None;
            }
        }
        // Qualification only falls back to a bare catalog key; unqualified names require
        // exactly one candidate across all schemas. The indexes retain that distinction.
        let fallback = self
            .relation_fallback
            .get_or_init(|| fallback::build(&self.model_tables));
        let key = if qualifier.is_some() {
            fallback.bare_keys.get(&bare)?
        } else {
            fallback.unique.get(&bare)?.as_ref()?
        };
        self.model_tables.get(key)
    }

    /// Tables are indexed by normalized name, so a quoted key such as `"Order Items"` is found
    /// by its quoted or unquoted spelling, the way it round-trips from the generator.
    pub fn table(&self, name: &str) -> Option<&CatalogTable> {
        self.model_tables
            .get(&names::normalize_table_name(name))
            .filter(|table| !self.is_proof_only_table(&table.name))
    }

    /// The line of a view's key in the catalog source.
    pub fn view_line(&self, view: &str) -> usize {
        self.locations.views.get(view).copied().unwrap_or(1)
    }

    pub fn materialized_view(&self, name: &str) -> Option<&super::model::CatalogView> {
        self.views
            .get(&names::normalize_table_name(name))
            .or_else(|| {
                let (schema, bare) = names::split_name(name);
                let schema = schema.as_deref()?;
                if self.declared_schema() != Some(schema) {
                    return None;
                }
                let key = no_mistakes_postgres_sql::idents::relation_part_key(&bare);
                self.views.get(&names::normalize_table_name(&key))
            })
            .or_else(|| self.view_relation(name))
            .filter(|view| view.materialized)
    }

    /// Resolve `name` only when catalog schema provenance proves the identity.
    pub fn proven_relation(&self, name: &str) -> Option<&CatalogTable> {
        self.relation(name)
            .filter(|table| self.same_relation(name, &table.name))
    }

    pub fn has_descendants(&self, relation: &str) -> Option<bool> {
        let table = self.proven_relation(relation)?;
        self.descendant_presence
            .get(&names::normalize_table_name(&table.name))
            .copied()
    }

    /// Whether `relation` is an ordinary table with `INHERITS` descendants.
    ///
    /// Declaratively partitioned tables enforce primary and unique keys across their
    /// partitions, so they return `false`.
    pub fn has_inheritance_descendants(&self, relation: &str) -> bool {
        let Some(table) = self.relation_evidence(relation) else {
            return false;
        };
        table.relation_kind == super::RelationKind::Table
            && self
                .inheritance_parents
                .contains(&names::normalize_table_name(&table.name))
    }

    /// Whether equality on `columns` holds `table` to at most one row on a default scan.
    pub fn columns_pin_one_row(&self, table: &str, columns: &[String]) -> bool {
        self.columns_pin_one_row_for_scan(table, columns, false)
    }

    /// Whether equality on `columns` holds `table` to at most one row, respecting `ONLY`.
    pub fn columns_pin_one_row_for_scan(
        &self,
        table: &str,
        columns: &[String],
        only: bool,
    ) -> bool {
        columns_pin_one_row(self.unique_keys_for_scan(table, only), columns)
    }

    /// Unique keys for row-lock reasoning, including immediate migration-defined indexes.
    pub fn unique_keys_for_lock(&self, table: &str, only: bool) -> Vec<Vec<String>> {
        self.unique_keys_including_migrations(table, only)
    }

    /// Plain immediate keys including proven, completed migration indexes.
    pub fn unique_keys_including_migrations(&self, table: &str, only: bool) -> Vec<Vec<String>> {
        let mut keys = self.unique_keys_for_scan(table, only);
        let catalog_table = self
            .relation(table)
            .filter(|_| only || !self.has_inheritance_descendants(table))
            .and_then(|relation| self.arbiter_table(&relation.name));
        if let Some(table) = catalog_table {
            for key in &table.migration_lock_keys {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
        }
        keys
    }

    pub fn columns_pin_one_row_for_lock(
        &self,
        table: &str,
        columns: &[String],
        only: bool,
    ) -> bool {
        columns_pin_one_row(self.unique_keys_for_lock(table, only), columns)
    }

    /// Whether `column` of a base table cannot hold NULL. `ctid` never does.
    /// Any other column uses the base-table identity, so a view that shares the name does not count.
    pub fn column_is_not_null(&self, table: &str, column: &str) -> bool {
        column == "ctid"
            || self.bounded_relation(table).is_some_and(|table| {
                table
                    .columns
                    .iter()
                    .any(|candidate| candidate.name == column && !candidate.nullable)
            })
    }

    /// Whether two SQL names have the same catalog identity. Equating a bare name with a
    /// schema-qualified one requires explicit evidence for the selected schema.
    pub fn same_relation(&self, left: &str, right: &str) -> bool {
        let left_normalized = names::normalize_table_name(left);
        let right_normalized = names::normalize_table_name(right);
        if left_normalized == right_normalized {
            return true;
        }
        let (left_schema, _) = names::split_name(left);
        let (right_schema, _) = names::split_name(right);
        if [left_schema.as_deref(), right_schema.as_deref()]
            .into_iter()
            .flatten()
            .any(|schema| self.schema.as_deref() != Some(schema))
        {
            return false;
        }
        self.relation(left)
            .zip(self.relation(right))
            .is_some_and(|(left, right)| left.name == right.name)
    }
}

fn columns_pin_one_row(keys: Vec<Vec<String>>, columns: &[String]) -> bool {
    let pinned: Vec<String> = columns
        .iter()
        .map(|column| names::normalize_identifier(column))
        .collect();
    keys.iter()
        .any(|key| !key.is_empty() && key.iter().all(|column| pinned.contains(column)))
}
