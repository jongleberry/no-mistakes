use super::{Options, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowList, CatalogObjectRef};
use std::collections::BTreeSet;

pub struct Compiled {
    pub(super) allowed_types: Vec<String>,
    pub(super) allow_enum_types: bool,
    pub(super) check_primary_keys: bool,
    pub(super) check_foreign_keys: bool,
    pub(super) allow: AllowList,
    pub(super) message: Option<String>,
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
}

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, options.schema_catalog_path.trim())?;
    if options.allowed_types.is_empty() {
        bail!("{RULE_ID} option allowedTypes: required and nonempty");
    }
    let mut seen = BTreeSet::new();
    for data_type in &options.allowed_types {
        let value = data_type.trim();
        if value.is_empty() {
            bail!("{RULE_ID} option allowedTypes: entries must be nonempty");
        }
        if !seen.insert(value.to_ascii_lowercase()) {
            bail!("{RULE_ID} option allowedTypes: duplicate entry {value}");
        }
    }
    if !options.check_primary_keys && !options.check_foreign_keys {
        bail!("{RULE_ID} option checkPrimaryKeys/checkForeignKeys: at least one must be true");
    }
    for entry in &options.allow {
        match entry.object.parse::<CatalogObjectRef>() {
            Ok(CatalogObjectRef::Constraint { .. }) => {}
            Ok(_) => bail!(
                "{RULE_ID} option allow: expected a constraint object ref, got {}",
                entry.object
            ),
            Err(_) => {}
        }
    }
    Ok(Compiled {
        allowed_types: options
            .allowed_types
            .iter()
            .map(|value| value.trim().to_string())
            .collect(),
        allow_enum_types: options.allow_enum_types,
        check_primary_keys: options.check_primary_keys,
        check_foreign_keys: options.check_foreign_keys,
        allow: AllowList::compile(RULE_ID, options.allow.clone())?,
        message,
    })
}
