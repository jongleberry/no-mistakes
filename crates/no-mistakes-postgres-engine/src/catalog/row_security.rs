use super::SchemaCatalog;

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRowSecurity {
    pub enabled: bool,
    pub forced: bool,
    pub policies: std::collections::BTreeMap<String, PolicyCommand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_details: Option<std::collections::BTreeMap<String, CatalogPolicyDetails>>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPolicyDetails {
    pub roles: Vec<String>,
    pub using: Option<String>,
    pub with_check: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PolicyCommand {
    All,
    Select,
    Insert,
    Update,
    Delete,
}
impl SchemaCatalog {
    pub fn has_complete_row_security(&self) -> bool {
        self.row_security.len() == self.model_tables.len()
    }

    /// Row security evidence for the resolved base relation, when the catalog recorded it.
    pub fn relation_row_security(&self, name: &str) -> Option<&CatalogRowSecurity> {
        let table = self.relation(name)?;
        self.row_security
            .get(&super::names::normalize_table_name(&table.name))
    }
}
