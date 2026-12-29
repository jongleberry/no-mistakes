use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum CatalogConflicts {
    #[default]
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum CatalogConflictTreatment {
    Skip,
    Both,
    #[default]
    Sql,
    Database,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PostgresCatalogCheckConfig {
    pub schema: Option<String>,
    pub sql_include: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runtime_tables: Vec<no_mistakes_rule_kernel::config::postgres::RuntimeTableDeclaration>,
    pub conflicts: CatalogConflicts,
    pub conflict_treatment: CatalogConflictTreatment,
    pub allow: Vec<CatalogConflictAllowance>,
}

impl PostgresCatalogCheckConfig {
    pub(super) fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogConflictAllowance {
    pub object: String,
    pub reason: String,
}
