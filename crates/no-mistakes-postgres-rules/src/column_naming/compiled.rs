use no_mistakes_postgres_engine::AllowList;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use regex::Regex;
use std::collections::BTreeMap;

pub struct Compiled {
    pub(super) type_rules: Vec<TypeCheck>,
    pub(super) name_type_rules: Vec<NameTypeCheck>,
    pub(super) skip_generated: bool,
    pub(super) ignore: Vec<Regex>,
    pub(super) forbidden: Vec<ForbiddenCheck>,
    pub(super) suffixes: BTreeMap<String, Vec<String>>,
    pub(super) reserved: Vec<ReservedCheck>,
    pub(super) target_mode: TargetMode,
    pub(super) target_names: Vec<TargetNameCheck>,
    pub(super) check_self: bool,
    pub(super) allow_referenced_column_name: bool,
    pub(super) singular: BTreeMap<String, String>,
    pub(super) follow: bool,
    pub(super) require: Option<RequireCheck>,
    pub(super) allow: AllowList,
    pub(super) message: Option<String>,
    pub(super) config: ConfigEntries,
}

impl Compiled {
    /// Report stale entries at their lines in the config.
    pub fn with_config_entries(mut self, config: ConfigEntries) -> Self {
        self.allow = self.allow.with_config_entries(config.clone());
        self.config = config;
        self
    }
}

pub(super) enum TargetMode {
    Off,
    LastWord,
    FullName,
}

pub(super) struct TypeCheck {
    pub(super) canonical_types: Vec<String>,
    pub(super) pattern: Regex,
    pub(super) raw: String,
    pub(super) hint: Option<String>,
}

pub(super) enum NameTypeMode {
    Allowed {
        display: Vec<String>,
        canonical: Vec<String>,
    },
    Forbidden(Vec<String>),
}

pub(super) struct NameTypeCheck {
    pub(super) pattern: Regex,
    pub(super) raw: String,
    pub(super) mode: NameTypeMode,
    pub(super) hint: Option<String>,
}

pub(super) struct ForbiddenCheck {
    pub(super) pattern: Regex,
    pub(super) raw: String,
    pub(super) hint: String,
}

pub(super) struct ReservedCheck {
    pub(super) suffix: String,
    pub(super) types: Vec<String>,
    pub(super) tables: Vec<String>,
    pub(super) hint: Option<String>,
}

pub(super) struct TargetNameCheck {
    pub(super) pattern: Regex,
    pub(super) name: String,
}

pub(super) struct RequireCheck {
    pub(super) types: Vec<String>,
    pub(super) pattern: Regex,
    pub(super) raw: String,
    pub(super) exempt: Vec<ExemptCheck>,
}

pub(super) struct ExemptCheck {
    pub(super) pattern: Regex,
    pub(super) raw: String,
}
