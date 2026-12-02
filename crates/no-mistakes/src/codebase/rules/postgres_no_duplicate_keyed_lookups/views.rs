use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_sql::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key,
};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Options {
    name_pattern: Option<String>,
    plain: Vec<String>,
    materialized: Vec<String>,
}

pub(super) struct Classification {
    pub(super) catalog_path: String,
    name_pattern: Option<Regex>,
    plain: BTreeSet<String>,
    materialized: BTreeSet<String>,
}

pub(super) enum Kind {
    Plain,
    Materialized,
    Unknown,
    Other,
}

impl Classification {
    pub(super) fn compile(options: Option<&Options>, catalog: &str) -> Result<Option<Self>> {
        let catalog = catalog.trim();
        if options.is_none() && catalog.is_empty() {
            return Ok(None);
        }
        let defaults = Options::default();
        let options = options.unwrap_or(&defaults);
        if catalog.is_empty() && options.plain.is_empty() && options.materialized.is_empty() {
            bail!("{RULE_ID} option views: provide schemaCatalogPath or a plain or materialized view list");
        }
        if !catalog.is_empty() {
            crate::codebase::postgres::require_catalog_path(RULE_ID, catalog)?;
        }
        let plain = names(&options.plain, "plain")?;
        let materialized = names(&options.materialized, "materialized")?;
        let conflict = plain.intersection(&materialized).next().or_else(|| {
            catalog.is_empty().then(|| {
                plain.iter().find(|name| matches_default(&materialized, name, "public"))
            }).flatten()
        });
        if let Some(name) = conflict {
            bail!("{RULE_ID} option views: {name} is listed as both plain and materialized");
        }
        let name_pattern = options
            .name_pattern
            .as_deref()
            .map(Regex::new)
            .transpose()
            .map_err(|error| anyhow::anyhow!("{RULE_ID} option views.namePattern: {error}"))?;
        Ok(Some(Self {
            catalog_path: catalog.to_owned(),
            plain,
            materialized,
            name_pattern,
        }))
    }

    pub(super) fn kind(
        &self,
        name: &str,
        catalog: Option<&crate::codebase::postgres::SchemaCatalog>,
    ) -> Kind {
        if let Some(catalog) = catalog {
            if let Some(view) = catalog.view_relation(name) {
                return if view.materialized {
                    Kind::Materialized
                } else {
                    Kind::Plain
                };
            }
            if catalog.bounded_relation(name).is_some() {
                return Kind::Other;
            }
        }
        if self.plain.contains(name) {
            Kind::Plain
        } else if self.materialized.contains(name) {
            Kind::Materialized
        } else if matches_default(&self.plain, name, &default_schema(catalog)) {
            Kind::Plain
        } else if matches_default(&self.materialized, name, &default_schema(catalog)) {
            Kind::Materialized
        } else if self
            .name_pattern
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(name))
        {
            Kind::Unknown
        } else {
            Kind::Other
        }
    }
}

fn default_schema(catalog: Option<&crate::codebase::postgres::SchemaCatalog>) -> String {
    relation_part_key(catalog.and_then(|catalog| catalog.declared_schema()).unwrap_or("public"))
}

fn matches_default(names: &BTreeSet<String>, name: &str, schema: &str) -> bool {
    let bare = relation_suffix_key(name);
    if bare == name {
        names.contains(&format!("{schema}.{name}"))
    } else {
        name.strip_suffix(bare).and_then(|prefix| prefix.strip_suffix('.')) == Some(schema)
            && names.contains(bare)
    }
}

fn names(values: &[String], option: &str) -> Result<BTreeSet<String>> {
    values
        .iter()
        .map(|value| {
            if value.trim().is_empty() {
                bail!("{RULE_ID} option views.{option}: relation name must not be empty");
            }
            parse_relation_identity(value.trim()).ok_or_else(|| {
                anyhow::anyhow!("{RULE_ID} option views.{option}: invalid relation name {value}")
            })
        })
        .collect()
}
