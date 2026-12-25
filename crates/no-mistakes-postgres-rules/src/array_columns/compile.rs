use super::{Options, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowList, CatalogObjectRef};

pub struct Compiled {
    pub(super) never: Vec<String>,
    pub(super) allow_types: Vec<String>,
    pub(super) allow_enums: bool,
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

    pub(super) fn listed(types: &[String], element: &str) -> bool {
        types
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(element))
    }
}

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, options.schema_catalog_path.trim())?;
    let overlap: Vec<&str> = options
        .allow_element_types
        .iter()
        .filter(|element| Compiled::listed(&options.never_allow_element_types, element))
        .map(String::as_str)
        .collect();
    if !overlap.is_empty() {
        bail!(
            "{RULE_ID} option allowElementTypes: overlaps neverAllowElementTypes: {}",
            overlap.join(", ")
        );
    }
    for entry in &options.allow {
        if let Ok(object) = entry.object.parse::<CatalogObjectRef>() {
            if !matches!(object, CatalogObjectRef::Column { .. }) {
                bail!(
                    "{RULE_ID} option allow: invalid object ref {} (expected column:<table>.<column>)",
                    entry.object
                );
            }
        }
    }
    Ok(Compiled {
        never: options.never_allow_element_types.clone(),
        allow_types: options.allow_element_types.clone(),
        allow_enums: options.allow_enum_elements,
        allow: AllowList::compile(RULE_ID, options.allow.clone())?,
        message,
    })
}
