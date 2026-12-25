use super::Options;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    require_catalog_path, AllowList, CatalogColumn, CatalogObjectRef,
};
use no_mistakes_postgres_sql::{decoded_parts, may_name_generated_array};
use regex::Regex;

pub struct Compiled {
    pub(super) types: Vec<String>,
    pub(super) names: Vec<Regex>,
    pub(super) name_raw: Vec<String>,
    pub(super) skip_generated: bool,
    pub(super) ignore: Vec<Regex>,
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

    pub(super) fn type_matches(&self, data_type: &str) -> bool {
        self.types.iter().any(|candidate| {
            candidate.eq_ignore_ascii_case(data_type)
                || (is_unbounded_varying(candidate) && is_safe_varying_typmod(data_type))
        })
    }

    pub(super) fn type_may_match(&self, column: &CatalogColumn) -> bool {
        let possible_schemas = column
            .type_uncertainty
            .as_ref()
            .and_then(|uncertainty| uncertainty.possible_schemas.shadowed_enum());
        let data_type = column.authored_data_type();
        self.type_matches(data_type)
            || self
                .types
                .iter()
                .any(|candidate| may_match_type(data_type, candidate, possible_schemas))
    }

    pub(super) fn matching_pattern(&self, name: &str) -> Option<&str> {
        self.names
            .iter()
            .zip(&self.name_raw)
            .find(|(pattern, _)| pattern.is_match(name))
            .map(|(_, raw)| raw.as_str())
    }

    pub(super) fn ignores(&self, table: &str) -> bool {
        self.ignore.iter().any(|pattern| pattern.is_match(table))
    }
}

fn may_match_type(authored: &str, configured: &str, possible_schemas: Option<&[String]>) -> bool {
    let authored_array = authored.strip_suffix("[]");
    let configured_array = configured.strip_suffix("[]");
    let mut authored = decoded_parts(authored_array.unwrap_or(authored));
    let mut configured = decoded_parts(configured_array.unwrap_or(configured));
    let authored_name = authored.pop().unwrap_or_default();
    let configured_name = configured.pop().unwrap_or_default();
    let possible_schemas = possible_schemas.map(|schemas| {
        if authored_array.is_none() && configured_array.is_some() {
            // The final schema already owns the authored name as a scalar enum.
            schemas.split_last().map_or(&[][..], |(_, earlier)| earlier)
        } else {
            schemas
        }
    });
    let owner_matches = match (possible_schemas, configured.as_slice()) {
        (Some(schemas), [owner]) => schemas
            .iter()
            .any(|schema| schema == "$user" || schema.eq_ignore_ascii_case(owner)),
        (Some(schemas), []) => !schemas.is_empty(),
        (Some(_), _) => false,
        (None, _) => authored.is_empty() || configured.is_empty() || authored == configured,
    };
    if !owner_matches {
        return false;
    }
    match (authored_array, configured_array) {
        (None, Some(_)) => may_name_generated_array(&authored_name, &configured_name),
        (Some(_), None) => may_name_generated_array(&configured_name, &authored_name),
        _ => authored_name.eq_ignore_ascii_case(&configured_name),
    }
}

fn is_unbounded_varying(data_type: &str) -> bool {
    matches!(
        data_type.to_ascii_lowercase().as_str(),
        "varchar" | "character varying" | "char varying"
    )
}

fn is_safe_varying_typmod(data_type: &str) -> bool {
    let lower = data_type.trim().to_ascii_lowercase();
    let Some((base, length)) = lower.split_once('(') else {
        return false;
    };
    if !matches!(
        base.trim(),
        "varchar" | "character varying" | "char varying"
    ) {
        return false;
    }
    let Some(length) = length.strip_suffix(')') else {
        return false;
    };
    length.trim().parse::<u32>().is_ok_and(|length| length > 0)
}

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(super::RULE_ID, options.schema_catalog_path.trim())?;
    if options.column_types.is_empty() {
        bail!("{} option columnTypes: empty", super::RULE_ID);
    }
    for entry in &options.allow {
        if let Ok(object) = entry.object.parse::<CatalogObjectRef>() {
            if !matches!(object, CatalogObjectRef::Column { .. }) {
                bail!(
                    "{} option allow: expected a column object ref, got {}",
                    super::RULE_ID,
                    entry.object
                );
            }
        }
    }
    Ok(Compiled {
        types: options.column_types.clone(),
        names: patterns("namePatterns", &options.name_patterns)?,
        name_raw: options.name_patterns.clone(),
        skip_generated: options.skip_generated_columns,
        ignore: patterns("ignoreTablePatterns", &options.ignore_table_patterns)?,
        allow: AllowList::compile(super::RULE_ID, options.allow.clone())?,
        message,
    })
}

fn patterns(option: &str, values: &[String]) -> Result<Vec<Regex>> {
    values
        .iter()
        .map(|pattern| {
            Regex::new(pattern).map_err(|error| {
                anyhow::anyhow!("{} option {option}: invalid regex: {error}", super::RULE_ID)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
