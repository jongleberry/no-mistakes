use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use serde::Deserialize;

pub const RULE_ID: &str = "postgres-sql-shape-policy";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShapeCatalogOptions {
    banned_shapes: Vec<String>,
}

pub(crate) use no_mistakes_rule_kernel::config::postgres::catalog_shapes_configured;
use no_mistakes_rule_kernel::config::postgres::COUNT_BOOLEAN_EXPRESSION;

#[doc(hidden)]
pub fn uses_schema_evidence(shapes: &[String]) -> bool {
    catalog_shapes_configured(shapes)
        || shapes
            .iter()
            .any(|shape| shape.eq_ignore_ascii_case(COUNT_BOOLEAN_EXPRESSION))
}

#[doc(hidden)]
pub fn requires_schema_catalog(rule: &RuleDef) -> Result<bool> {
    let options: ShapeCatalogOptions = rule.try_rule_options()?;
    Ok(uses_schema_evidence(&options.banned_shapes))
}
