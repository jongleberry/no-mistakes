use super::Compiled;
use no_mistakes_postgres_engine::{canonical_key, CatalogColumn, CatalogObjectRef, SchemaCatalog};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Scan {
    pub(super) findings: Vec<no_mistakes_rule_kernel::finding::RuleFinding>,
    pub(super) warning: crate::Deferred,
    unresolved: BTreeSet<String>,
}

impl Scan {
    pub(super) fn defer(&mut self, object: &CatalogObjectRef) {
        self.unresolved.insert(canonical_key(&object.to_string()));
    }

    pub(super) fn allowances(&self, allow: &no_mistakes_postgres_engine::AllowList) -> Vec<usize> {
        allow
            .entry_keys()
            .filter_map(|(index, key)| self.unresolved.contains(key).then_some(index))
            .collect()
    }
}

pub(super) fn allowed(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    column: &CatalogColumn,
    is_domain: bool,
) -> bool {
    let data_type = column.authored_data_type();
    compiled
        .allowed_types
        .iter()
        .any(|value| value.eq_ignore_ascii_case(data_type))
        || (!is_domain
            && column.authored_array_type.is_none()
            && allowed_enum_type(catalog, compiled, data_type))
        || (compiled.allow_enum_types
            && !is_domain
            && column.authored_array_type.is_none()
            && catalog.enum_type(data_type).is_some())
}

fn allowed_enum_type(catalog: &SchemaCatalog, compiled: &Compiled, data_type: &str) -> bool {
    let Some(data_enum) = catalog.enum_type_strict(data_type) else {
        return false;
    };
    compiled
        .allowed_types
        .iter()
        .filter_map(|value| catalog.enum_type_strict(value))
        .any(|allowed_enum| allowed_enum.name == data_enum.name)
}
