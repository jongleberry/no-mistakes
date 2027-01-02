pub const RULE_ID: &str = "postgres-catalog-counts";

#[doc(hidden)]
pub fn sql_shapes_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-shape", "sql-unanalyzable"])
}

#[doc(hidden)]
pub fn sql_complexity_shapes_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-shape"])
}

#[doc(hidden)]
pub fn sql_failure_lines_requested(rule: &crate::config::v2::schema::RuleDef) -> bool {
    selector_requested(rule, &["sql-unanalyzable"])
}

fn selector_requested(rule: &crate::config::v2::schema::RuleDef, kinds: &[&str]) -> bool {
    rule.options
        .get("shapes")
        .and_then(|value| value.as_sequence())
        .is_some_and(|mut shapes| {
            shapes.any(|shape| {
                shape
                    .get("select")
                    .and_then(|select| select.get("kind"))
                    .and_then(|value| value.as_str())
                    .is_some_and(|kind| kinds.contains(&kind))
            })
        })
}
