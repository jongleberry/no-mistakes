use crate::schema_state::replay::possible_tables::may_have_untracked_binding;
use crate::schema_state::{SchemaState, SqlQualifiedName};

pub(super) fn unqualified_array_can_shadow_catalog(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> bool {
    let Some(element) = name
        .name
        .strip_prefix('_')
        .filter(|_| name.schema.is_none())
    else {
        return false;
    };
    let path = &state.search_path;
    let preceding = path
        .iter()
        .position(|schema| schema == "pg_catalog")
        .map_or(&[][..], |position| &path[..position]);
    if preceding.iter().any(|schema| schema != "pg_temp") {
        return true;
    }
    let temp_precedes = preceding.iter().any(|schema| schema == "pg_temp")
        || !path.iter().any(|schema| schema == "pg_temp");
    // The temporary namespace can contain the array name itself or a type that generated it.
    temp_precedes
        && [&name.name, element]
            .into_iter()
            .any(|name| temp_type_may_exist(state, name))
}

fn temp_type_may_exist(state: &SchemaState, name: &str) -> bool {
    let key = ("pg_temp".to_owned(), name.to_owned());
    may_have_untracked_binding(state, "pg_temp", name)
        || state.relations.contains_key(&key)
        || state.possible_tables.contains_key(&key)
        || state.enums.contains_key(&key)
        || state.domains.contains_key(&key)
}

impl SchemaState {
    pub(in crate::schema_state) fn fresh_schema_excludes_type(
        &self,
        schema: &str,
        name: &str,
    ) -> bool {
        // The type resolver already checks replayed domains, enums, and row types.
        // Leave generated array names and potentially truncated identifiers uncertain.
        self.fresh_type_schemas
            .get(schema)
            .is_some_and(|names| !names.contains(name))
            && !name.starts_with('_')
            && name.len() + char::MAX.len_utf8() <= 63
            && !self
                .possible_tables
                .contains_key(&(schema.to_owned(), name.to_owned()))
    }

    pub(in crate::schema_state::replay) fn operator_schema(
        &self,
        unknown_path: bool,
    ) -> Option<String> {
        // Unlike type lookup, operator lookup skips the temporary namespace.
        let mut schemas = self
            .search_path
            .iter()
            .filter(|s| !matches!(s.as_str(), "pg_temp" | "pg_catalog"));
        let schema = schemas.next()?;
        // A snapshot overload in a newly created namespace cannot be assumed to
        // predate this declaration, even when the search paths agree.
        (!unknown_path
            && schemas.next().is_none()
            && !self.created_operator_schemas.contains(schema))
        .then(|| schema.clone())
    }

    pub(in crate::schema_state::replay) fn catalog_alias_is_visible(&self, alias: &str) -> bool {
        let path = &self.search_path;
        let preceding = path
            .iter()
            .position(|schema| schema == "pg_catalog")
            .map_or(&[][..], |position| &path[..position]);
        // pg_temp is implicitly first for type lookups unless positioned explicitly.
        if !path.iter().any(|schema| schema == "pg_temp") && temp_type_may_exist(self, alias) {
            return false;
        }
        preceding.iter().all(|schema| {
            if schema == "pg_temp" {
                !temp_type_may_exist(self, alias)
            } else {
                self.fresh_schema_excludes_type(schema, alias)
                    && crate::schema_state::type_identity::qualified_type_identity(
                        self,
                        Some(schema),
                        alias,
                        path,
                    )
                    .is_none()
            }
        })
    }
}

impl super::TypeBinding {
    pub(in crate::schema_state::replay) fn catalog_text(
        &self,
        state: &SchemaState,
        data_type: &str,
    ) -> bool {
        self.catalog_builtin
            && (data_type == "pg_catalog.text"
                || (data_type == "text"
                    && state.catalog_first()
                    && state.relation("pg_temp", "text").is_none()))
    }

    pub(in crate::schema_state::replay) fn is_catalog_builtin(
        &self,
        state: &SchemaState,
        type_name: Option<&SqlQualifiedName>,
        data_type: &str,
    ) -> bool {
        match type_name {
            None => crate::schema_state::pg_type::is_builtin_format_type(
                data_type.trim().trim_end_matches("[]").trim(),
            ),
            Some(name) => {
                self.catalog_builtin
                    && (name.schema.as_deref() == Some("pg_catalog")
                        || (name.schema.is_none()
                            && state.catalog_first()
                            && !temp_type_may_exist(state, &name.name)))
            }
        }
    }

    pub(in crate::schema_state::replay) fn prepare_column_update(
        &self,
        state: &SchemaState,
        type_name: Option<&SqlQualifiedName>,
        data_type: &str,
        catalog_array: Option<&str>,
        provenance: &crate::schema_state::SchemaProvenance,
    ) -> ColumnTypeUpdate {
        ColumnTypeUpdate {
            data_type: data_type.to_owned(),
            catalog_text: self.catalog_text(state, data_type),
            catalog_builtin: self.is_catalog_builtin(state, type_name, data_type),
            catalog_array: self.catalog_array(catalog_array).map(str::to_owned),
            enum_type: self.enum_type.clone(),
            row_type: self.row_type.clone(),
            domain_type: self.domain_name(data_type),
            statement_step: state.type_lookup_step,
            type_uncertainty: self.uncertainty(provenance),
            provenance: provenance.clone(),
        }
    }
}

pub(in crate::schema_state::replay) struct ColumnTypeUpdate {
    data_type: String,
    catalog_text: bool,
    catalog_builtin: bool,
    catalog_array: Option<String>,
    enum_type: Option<(String, String)>,
    row_type: Option<(String, String)>,
    domain_type: Option<String>,
    statement_step: Option<usize>,
    type_uncertainty: Option<crate::schema_state::ColumnTypeUncertainty>,
    provenance: crate::schema_state::SchemaProvenance,
}

impl ColumnTypeUpdate {
    pub(in crate::schema_state::replay) fn apply(
        &self,
        column: &mut crate::schema_state::SchemaColumn,
    ) {
        column.last_binding_change = Some(Box::new(self.provenance.clone()));
        self.data_type.clone_into(&mut column.data_type);
        column.catalog_text = self.catalog_text;
        column.catalog_builtin = self.catalog_builtin;
        column.catalog_array.clone_from(&self.catalog_array);
        column.enum_type.clone_from(&self.enum_type);
        column.row_type.clone_from(&self.row_type);
        column.domain_type.clone_from(&self.domain_type);
        column.statement_step = self.statement_step;
        column.type_uncertainty.clone_from(&self.type_uncertainty);
    }
}
