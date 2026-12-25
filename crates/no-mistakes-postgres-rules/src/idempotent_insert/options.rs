use serde::Deserialize;
use std::collections::HashMap;

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: Option<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub unanalyzable_sql: String,
    #[serde(default = "default_true")]
    pub scan_embedded: bool,
    #[serde(default = "default_true")]
    pub check_convergence: bool,
    #[serde(default = "default_true")]
    pub check_volatility: bool,
    #[serde(default = "default_true")]
    pub check_arbiter: bool,
    #[serde(default = "default_true")]
    pub check_triggers: bool,
    #[serde(default = "default_true")]
    pub check_generated: bool,
    pub replay_safe_trigger_functions: Vec<String>,
    pub trigger_written_columns: HashMap<String, Vec<String>>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            schema_catalog_path: None,
            include: Vec::new(),
            exclude: Vec::new(),
            sql_include: Vec::new(),
            sql_include_locked: false,
            import_specifier: String::new(),
            executor_names: Vec::new(),
            extra_executor_names: None,
            exclude_executor_names: Vec::new(),
            executor_factory_names: Vec::new(),
            executor_type_names: Vec::new(),
            trusted_sql_tags: Vec::new(),
            unanalyzable_sql: String::new(),
            scan_embedded: true,
            check_convergence: true,
            check_volatility: true,
            check_arbiter: true,
            check_triggers: true,
            check_generated: true,
            replay_safe_trigger_functions: Vec::new(),
            trigger_written_columns: HashMap::new(),
        }
    }
}
