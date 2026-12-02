use super::SchemaCatalog;

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRowSecurity {
    pub enabled: bool,
    pub forced: bool,
    pub policies: std::collections::BTreeMap<String, PolicyCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PolicyCommand {
    All,
    Select,
    Insert,
    Update,
    Delete,
}
impl SchemaCatalog {
    /// Row security evidence for the resolved base relation, when the catalog recorded it.
    pub fn relation_row_security(&self, name: &str) -> Option<&CatalogRowSecurity> {
        let table = self.relation(name)?;
        self.row_security
            .get(&super::names::normalize_table_name(&table.name))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn row_security_resolves_through_the_catalog_relation() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/postgres-lock-written-rows-only/fixture/statement-lock-edges",
        );
        let catalog =
            crate::SchemaCatalog::load(&root, "schema.json", &crate::test_support::FsSources)
                .unwrap();
        let security: &crate::CatalogRowSecurity =
            catalog.relation_row_security("lock_edges.secured").unwrap();
        assert!(security.enabled && security.forced);
        assert_eq!(security.policies["visible"], crate::PolicyCommand::Select);
        assert_eq!(security.policies["writable"], crate::PolicyCommand::Update);
        assert!(!catalog.relation_row_security("scores").unwrap().enabled);
        assert!(catalog.relation_row_security("other.secured").is_none());
    }
}
