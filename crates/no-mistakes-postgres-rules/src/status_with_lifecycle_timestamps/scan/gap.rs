use super::{CatalogColumn, SchemaCatalog, SchemaProvenance, RULE_ID};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Gap<'a> {
    Storage(&'a SchemaProvenance),
    Status(&'a SchemaProvenance),
    Catalog(&'a str, &'a str),
}

impl<'a> Gap<'a> {
    pub(super) fn storage(
        catalog: &'a SchemaCatalog,
        table: &'a str,
        column: &'a CatalogColumn,
    ) -> Option<Self> {
        if let Some(origin) = catalog.unresolved_storage(table, column) {
            return Some(Self::Storage(origin));
        }
        let ty = &column.data_type;
        if catalog.shape_domain_storage(table, &column.name).is_some()
            || super::is_scalar_timestamp(ty)
            || no_mistakes_postgres_sql::schema_state::is_builtin_format_type(ty)
            || catalog.enum_type(ty).is_some()
        {
            return None;
        }
        Some(Self::Catalog(table, &column.name))
    }

    pub(super) fn warning(self) -> String {
        let location = match self {
            Self::Storage(origin) => format!("{}:{}", origin.file, origin.line),
            Self::Catalog(table, column) => format!("{table}.{column}"),
            Self::Status(origin) => return format!(
                "{RULE_ID} skipped checks with unresolved PostgreSQL column types (first at {}:{}); include their declarations in sqlInclude or supply --connection-env or schemaCatalogPath",
                origin.file, origin.line
            ),
        };
        format!("{RULE_ID} could not determine lifecycle timestamp storage for {location}. Include the CREATE DOMAIN declaration in postgresCatalog.sqlInclude. For an enum, include its CREATE TYPE declaration or supply a catalog with enum definitions")
    }
}
