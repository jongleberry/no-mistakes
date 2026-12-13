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
}
