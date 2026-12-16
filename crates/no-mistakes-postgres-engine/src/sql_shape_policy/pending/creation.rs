//! CREATE IF NOT EXISTS guards the whole relation, including LIKE and INHERITS.
use super::super::binding::binding;
use super::{targets, GuardedAdd, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange};

pub(super) enum Decision {
    Skip,
    Apply,
    Uncertain,
}

pub(super) struct History<'a> {
    pub catalog: &'a SchemaCatalog,
    pub earlier: &'a [PendingChange],
    pub defaults: &'a [String],
    pub replayed: bool,
}

impl History<'_> {
    fn excludes_change(&self, change: &PendingChange, name: &str) -> bool {
        if change.action == ColumnAction::RenameSource {
            let parts = no_mistakes_postgres_sql::decoded_parts(name);
            return matches!(parts.as_slice(), [.., schema, _] if !targets::on_path(change, self.defaults, schema));
        }
        change.creates_table
            && !change.incomplete_history
            && change.path.is_none()
            && super::super::binding::already_present(
                self.catalog,
                self.earlier,
                self.defaults,
                change,
                name,
            )
    }

    pub(super) fn decision(
        &self,
        change: &PendingChange,
        owner: Option<&str>,
        wanted: &str,
        guarded: &mut GuardedAdd,
        definite: bool,
        name: &str,
    ) -> Decision {
        if guarded.active() && !definite && self.excludes_change(change, name) {
            return Decision::Skip;
        }
        if change.action == ColumnAction::GuardedAdd {
            guarded.record(change, definite);
            return Decision::Skip;
        }
        if change.guarded_create_start.is_none() {
            return Decision::Apply;
        }
        // A bare CREATE and read on the same single-schema path agree even
        // when the catalog has column types but no search-path inventory.
        let owner = owner.or_else(|| self.single_schema(change).filter(|_| definite));
        match owner.and_then(|schema| self.occupied(change, schema)) {
            Some(true) => Decision::Skip,
            Some(false) => {
                if change.column.is_none() {
                    guarded.record(change, definite);
                }
                Decision::Apply
            }
            // A non-boolean creation leaves only the rename branch to check.
            None if self.non_boolean(change, wanted) => Decision::Skip,
            None => Decision::Uncertain,
        }
    }

    fn single_schema<'a>(&'a self, change: &'a PendingChange) -> Option<&'a str> {
        let path = match change.path.as_deref()? {
            [] => self.defaults,
            path => path,
        };
        match path {
            [schema] => Some(schema),
            _ => None,
        }
    }

    // A DROP of another schema's namesake cannot vacate this destination.
    // Resolve each change against its own path and inventory at that statement.
    fn occupied(&self, change: &PendingChange, schema: &str) -> Option<bool> {
        for item in self.earlier.iter().rev() {
            // An explicit CREATE emits one record per declared column.
            if item.table != change.table || (item.column.is_some() && !item.creates_table) {
                continue;
            }
            match binding(self.catalog, item, self.defaults) {
                Some(owner) if owner != schema => continue,
                Some(_) => return Some(item.rename.is_some() || item.creates_table),
                None if !targets::on_path(item, self.defaults, schema) => continue,
                // A successful bare DROP has no other possible owner here.
                None if item.rename.is_none()
                    && !item.creates_table
                    && self.single_schema(item).is_some() =>
                {
                    return Some(false)
                }
                None => return None,
            }
        }
        Some(false)
    }

    pub(super) fn copy_name<'a>(
        &self,
        change: &PendingChange,
        source: &'a str,
    ) -> Option<std::borrow::Cow<'a, str>> {
        if super::relation_suffix_key(source) != source {
            return Some(source.into());
        }
        // Only a proven earlier relation can override a temporary shadow.
        // The copy uses the inventory at CREATE even if the path later changes.
        let path = match &change.copy_temporary {
            Some(temp) => &temp.earlier_schemas[..],
            None => match change.path.as_deref()? {
                [] => self.defaults,
                path => path,
            },
        };
        let schema = super::super::binding::source_owner(
            self.catalog,
            change,
            path,
            source,
            self.earlier,
            self.defaults,
        )?;
        Some(super::source_name(Some(schema), source))
    }

    fn non_boolean(&self, change: &PendingChange, wanted: &str) -> bool {
        let source = match &change.action {
            ColumnAction::Like(source) | ColumnAction::Inherited(source) => source,
            _ => return change.boolean == Some(false),
        };
        let Some(source) = self.copy_name(change, source) else {
            return false;
        };
        let Some(table) = self.catalog.bounded_relation(&source) else {
            return false;
        };
        // A changed template must be judged at CREATE, before later mutations.
        for item in self.earlier.iter().rev() {
            if item
                .column
                .as_deref()
                .is_some_and(|column| column != wanted)
            {
                continue;
            }
            let owner = binding(self.catalog, item, self.defaults);
            if let Some(definite) = targets::target(
                self.catalog,
                table,
                &source,
                item,
                owner,
                (self.defaults, false, self.earlier),
                !self.replayed,
            ) {
                return definite
                    && item.guarded_create_start.is_none()
                    && item.action == ColumnAction::Other
                    && item.boolean == Some(false);
            }
        }
        !self.replayed
            && table.columns.iter().any(|column| {
                column.name == wanted
                    && column.type_uncertainty.is_none()
                    && column.data_type != "boolean"
            })
    }
}
