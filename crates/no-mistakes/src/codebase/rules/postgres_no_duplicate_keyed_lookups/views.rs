use super::RULE_ID;
use crate::codebase::postgres::SchemaCatalog;
use anyhow::{bail, Result};
use no_mistakes_postgres_sql::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key,
};
use regex::Regex;
use serde::Deserialize;
use std::{borrow::Cow, collections::BTreeSet};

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
            return Err(no_mistakes_postgres_engine::catalog::MissingCatalogPath::new(
                format!("{RULE_ID} option views: provide schemaCatalogPath or a plain or materialized view list"),
            )
            .into());
        }
        if !catalog.is_empty() {
            crate::codebase::postgres::require_catalog_path(RULE_ID, catalog)?;
        }
        let plain = names(&options.plain, "plain")?;
        let materialized = names(&options.materialized, "materialized")?;
        let conflict = plain.intersection(&materialized).next().or_else(|| {
            catalog
                .is_empty()
                .then(|| {
                    plain
                        .iter()
                        .find(|name| matches_default(&materialized, name, "public"))
                })
                .flatten()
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

    pub(super) fn validate_catalog_fallback(&self, catalog: &SchemaCatalog) -> Result<()> {
        let schema = default_schema(Some(catalog));
        for name in &self.plain {
            if !matches_default(&self.materialized, name, &schema) {
                continue;
            }
            let bare = relation_suffix_key(name);
            let qualified = format!("{schema}.{bare}");
            if catalog_kind(catalog, &catalog_name(catalog, &qualified)).is_none() {
                bail!(
                    "{RULE_ID} option views: {qualified} is listed as both plain and materialized"
                );
            }
        }
        Ok(())
    }

    pub(super) fn kind(
        &self,
        name: &str,
        database_qualified: Option<&str>,
        catalog: Option<&SchemaCatalog>,
    ) -> Kind {
        if let Some(kind) =
            catalog.and_then(|catalog| catalog_kind(catalog, &catalog_name(catalog, name)))
        {
            return kind;
        }
        let name = database_qualified.unwrap_or(name);
        let schema = default_schema(catalog);
        if self.plain.contains(name) {
            Kind::Plain
        } else if self.materialized.contains(name) {
            Kind::Materialized
        } else if matches_default(&self.plain, name, &schema) {
            Kind::Plain
        } else if matches_default(&self.materialized, name, &schema) {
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

pub(super) fn catalog_name<'a>(catalog: &SchemaCatalog, name: &'a str) -> Cow<'a, str> {
    let qualified = default_qualified_name(name, Some(catalog));
    let bare = relation_suffix_key(name);
    let public_name =
        matches!(&qualified, Cow::Owned(_)) || name.strip_prefix("public.") == Some(bare);
    if catalog.declared_schema().is_none()
        && public_name
        && catalog.has_exact_relation(bare)
        && catalog_kind(catalog, &qualified).is_none()
    {
        return Cow::Borrowed(bare);
    }
    qualified
}

pub(super) fn default_qualified_name<'a>(
    name: &'a str,
    catalog: Option<&SchemaCatalog>,
) -> Cow<'a, str> {
    if relation_suffix_key(name) == name {
        Cow::Owned(format!("{}.{name}", default_schema(catalog)))
    } else {
        Cow::Borrowed(name)
    }
}

fn catalog_kind(catalog: &SchemaCatalog, name: &str) -> Option<Kind> {
    if let Some(view) = catalog.view_relation(name) {
        return Some(if view.materialized {
            Kind::Materialized
        } else {
            Kind::Plain
        });
    }
    catalog.bounded_relation(name).map(|_| Kind::Other)
}

fn default_schema(catalog: Option<&SchemaCatalog>) -> String {
    relation_part_key(
        catalog
            .and_then(|catalog| catalog.declared_schema())
            .unwrap_or("public"),
    )
}

fn matches_default(names: &BTreeSet<String>, name: &str, schema: &str) -> bool {
    let bare = relation_suffix_key(name);
    if bare == name {
        names.contains(&format!("{schema}.{name}"))
    } else {
        name.strip_suffix(bare)
            .and_then(|prefix| prefix.strip_suffix('.'))
            == Some(schema)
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
