use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use serde::Deserialize;

pub const RULE_ID: &str = "postgres-sql-shape-policy";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShapeCatalogOptions {
    banned_shapes: Vec<String>,
}

pub(crate) fn catalog_shapes_configured(shapes: &[String]) -> bool {
    shapes.iter().any(|shape| {
        [
            "updated-at-sweep",
            "disjoint-target-or",
            "vacuous-not-null-or",
            "upsert-overwrites-all",
        ]
        .iter()
        .any(|name| shape.eq_ignore_ascii_case(name))
    })
}

pub(crate) fn uses_schema_evidence(shapes: &[String]) -> bool {
    catalog_shapes_configured(shapes)
        || shapes
            .iter()
            .any(|shape| shape.eq_ignore_ascii_case("count-boolean-expression"))
}

pub(crate) fn requires_schema_catalog(rule: &RuleDef) -> Result<bool> {
    let options: ShapeCatalogOptions = rule.try_rule_options()?;
    Ok(uses_schema_evidence(&options.banned_shapes))
}
