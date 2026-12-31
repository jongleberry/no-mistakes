use serde::{Deserialize, Serialize};

/// PostgreSQL locations and executor targets declared once on a project.
///
/// `sqlInclude` and `schemaCatalogPath` are project-root-relative, like
/// [`super::Project::include`]. Rule options stay repository-relative; config
/// load prefixes `project.root` when it copies these into a rule.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ProjectPostgresConfig {
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub django_migrations: std::collections::BTreeMap<String, DjangoApp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub django_auth_user_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub django_settings_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub migration_order: Option<MigrationOrder>,
    pub sql_include: Vec<String>,
    pub schema_catalog_path: Option<String>,
    pub unanalyzable_sql: Option<String>,
    pub executors: Option<ProjectPostgresExecutors>,
}

/// Executor module, factories, types, and trusted SQL tags for one project.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ProjectPostgresExecutors {
    pub import_specifier: String,
    pub executor_names: Option<Vec<String>>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub factory_names: Vec<String>,
    pub type_names: Vec<String>,
    pub trusted_sql_tags: Vec<ProjectPostgresTrustedSqlTag>,
}

/// A parameterized SQL tag imported from `module`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectPostgresTrustedSqlTag {
    pub module: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DjangoApp {
    pub include: Vec<String>,
    pub implicit_primary_key: Option<ImplicitPrimaryKey>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub enum ImplicitPrimaryKey {
    AutoField,
    BigAutoField,
    SmallAutoField,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MigrationOrder {
    SqlFirst,
}
