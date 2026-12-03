use crate::config::v2::schema::RuleDef;
use serde_yaml::Value;

pub(super) fn application_requires_schema_catalog(rule: &RuleDef) -> bool {
    let options = &rule.options;
    let path = options
        .get("schemaCatalogPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match rule.rule.as_str() {
        "postgres-redundant-index" => {
            options.get("useSchemaCatalog").and_then(Value::as_bool) == Some(true)
        }
        "postgres-lock-ordering" | "postgres-lock-written-rows-only" => !path.is_empty(),
        "postgres-required-predicates" => {
            !path.trim().is_empty()
                || options.get("partitionKeys").and_then(Value::as_str) == Some("require")
        }
        "postgres-json-relation-ids" => {
            !path.trim().is_empty()
                || options
                    .get("keyColumnMap")
                    .and_then(Value::as_mapping)
                    .is_some_and(|map| !map.is_empty())
                || options
                    .get("fingerprintNamePattern")
                    .is_some_and(|pattern| !pattern.is_null())
        }
        "postgres-no-duplicate-keyed-lookups" => !path.trim().is_empty(),
        "postgres-sql-shape-policy" => sql_shapes_require_schema_catalog(options),
        id => crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&id),
    }
}

fn sql_shapes_require_schema_catalog(options: &Value) -> bool {
    options
        .get("bannedShapes")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|shape| {
            [
                "disjoint-target-or",
                "vacuous-not-null-or",
                "upsert-overwrites-all",
            ]
            .iter()
            .any(|catalog_shape| shape.eq_ignore_ascii_case(catalog_shape))
        })
}
