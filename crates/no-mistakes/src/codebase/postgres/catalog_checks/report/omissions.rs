use super::{escape_controls, Reports};
use no_mistakes_postgres_engine::SchemaCatalog;

impl Reports {
    pub(in super::super) fn scoped_query_projection(
        &mut self,
        rule: &str,
        catalog: &SchemaCatalog,
    ) {
        let message = if catalog.is_migration_only() {
            let omitted = catalog.scoped_query_omissions();
            let relations = omitted
                .iter()
                .map(|(name, sites)| {
                    if sites.is_empty() {
                        return name.clone();
                    }
                    let locations = sites
                        .iter()
                        .map(|site| format!("{}:{}", site.file, site.line))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{name} ({locations})")
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("{rule} checked PostgreSQL relations with proven schema and skipped {relations} because migrations were uncertain")
        } else {
            format!("{rule} checked catalogued PostgreSQL objects and skipped uncatalogued migration objects; regenerate the schema catalog or supply --connection-env")
        };
        self.warnings.insert(escape_controls(&message));
    }
}
