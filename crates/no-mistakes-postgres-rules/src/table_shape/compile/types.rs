use super::super::expr::CompiledFunctionName;
use super::template::NameTemplate;
use no_mistakes_postgres_engine::{AllowList, TriggerEvent, TriggerTiming};
use regex::Regex;

pub struct Compiled {
    pub source_mode: bool,
    pub(in super::super) schema_catalog_path: String,
    pub(in super::super) shapes: Vec<Shape>,
    pub(in super::super) sql_include: Vec<String>,
    pub(in super::super) unreferenced: bool,
    pub(in super::super) write_only: bool,
    pub(in super::super) report_discriminant_triggers: bool,
    pub(in super::super) report_duplicate_count_owners: bool,
    pub(in super::super) banned: Vec<Banned>,
    pub(in super::super) allow: AllowList,
    pub(in super::super) message: Option<String>,
}

impl Compiled {
    /// Report stale entries at their lines in the config.
    pub fn with_config_entries(
        mut self,
        config: no_mistakes_rule_kernel::config_entries::ConfigEntries,
    ) -> Self {
        self.allow = self.allow.with_config_entries(config);
        self
    }

    pub fn schema_catalog_path(&self) -> &str {
        &self.schema_catalog_path
    }

    pub fn with_report_path(mut self, path: impl Into<String>) -> Self {
        self.schema_catalog_path = path.into();
        self
    }

    pub fn sql_include(&self) -> &[String] {
        &self.sql_include
    }

    pub fn usage_active(&self) -> bool {
        self.unreferenced || self.write_only
    }
}

pub(in super::super) struct Shape {
    pub(in super::super) name: String,
    pub(in super::super) table_pattern: Regex,
    pub(in super::super) match_columns: Vec<String>,
    pub(in super::super) match_column_pattern: Option<Regex>,
    pub(in super::super) match_primary_key_default_function: Option<CompiledFunctionName>,
    pub(in super::super) match_primary_key_column: Option<String>,
    pub(in super::super) allowed_types: Vec<String>,
    pub(in super::super) forbidden_types: Vec<String>,
    pub(in super::super) stored_columns_only: bool,
    pub(in super::super) comment_reason_tokens: Vec<String>,
    pub(in super::super) match_default_only_range_partition: bool,
    pub(in super::super) report_duplicate_column_sets: bool,
    pub(in super::super) columns: Vec<RequiredColumn>,
    pub(in super::super) primary_key_types: Vec<String>,
    pub(in super::super) forbidden: Vec<String>,
    pub(in super::super) triggers: Vec<TriggerNeed>,
}

pub(in super::super) enum ColumnTarget {
    Name(NameTemplate),
    Names(Vec<NameTemplate>),
    Pattern { regex: Regex, source: String },
}

pub(in super::super) struct GeneratedFrom {
    pub(in super::super) function: CompiledFunctionName,
    pub(in super::super) column: String,
}

pub(in super::super) struct RequiredColumn {
    pub(in super::super) target: ColumnTarget,
    pub(in super::super) data_type: Option<String>,
    pub(in super::super) nullable: Option<bool>,
    pub(in super::super) foreign_key: Option<bool>,
    pub(in super::super) on_delete: Option<String>,
    pub(in super::super) references: Option<Vec<String>>,
    pub(in super::super) generated_from: Option<GeneratedFrom>,
}

pub(in super::super) struct TriggerNeed {
    pub(in super::super) function: String,
    pub(in super::super) timing: TriggerTiming,
    pub(in super::super) events: Vec<TriggerEvent>,
    pub(in super::super) for_each_row: bool,
}

pub(in super::super) struct Banned {
    pub(in super::super) pattern: Regex,
    pub(in super::super) source: String,
    pub(in super::super) message: String,
}
