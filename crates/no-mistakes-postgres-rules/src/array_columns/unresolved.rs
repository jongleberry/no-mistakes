use super::scan::{column_object, element_type};
use super::{Compiled, Options, RULE_ID};
use no_mistakes_postgres_engine::{AllowList, SchemaCatalog};
use no_mistakes_postgres_sql::decoded_parts;

pub(super) enum Deferral {
    Policy,
    MatchingAllowance,
}

// An explicit array needs no type lookup unless its element might be an
// exempt enum. A generated PostgreSQL array name can hide the array itself.
pub(super) fn deferral(data_type: &str, allow_enums: bool, allowed: &[String]) -> Option<Deferral> {
    if let Some(element) = element_type(data_type) {
        return (allow_enums && !Compiled::listed(allowed, element)).then_some(Deferral::Policy);
    }
    if decoded_parts(data_type)
        .last()
        .is_some_and(|name| name.starts_with('_'))
    {
        Some(Deferral::Policy)
    } else {
        Some(Deferral::MatchingAllowance)
    }
}

pub fn first_unknown_array_type<'a>(
    catalog: &'a SchemaCatalog,
    options: &Options,
) -> Option<&'a no_mistakes_postgres_sql::SchemaProvenance> {
    let allow = (!options.allow.is_empty() && catalog.can_audit_shape_inventory_allowances())
        .then(|| AllowList::compile(RULE_ID, options.allow.clone()).ok())
        .flatten()
        .map(|allow| allow.bind_catalog_columns(catalog));
    catalog
        .logical_tables()
        .flat_map(|table| {
            let allow = allow.as_ref();
            table.columns.iter().filter_map(move |column| {
                let origin = catalog.unknown_shape_column_type(&table.name, &column.name)?;
                let deferred = match deferral(
                    &column.data_type,
                    options.allow_enum_elements,
                    &options.allow_element_types,
                )? {
                    Deferral::Policy => true,
                    Deferral::MatchingAllowance => allow.is_some_and(|allow| {
                        allow
                            .matching_objects([&column_object(&table.name, &column.name)])
                            .any(|matched| matched)
                    }),
                };
                deferred.then_some(origin)
            })
        })
        .min()
}
