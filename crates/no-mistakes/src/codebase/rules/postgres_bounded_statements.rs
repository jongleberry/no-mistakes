pub const RULE_ID: &str = "postgres-bounded-statements";

use no_mistakes_rule_kernel::config::postgres::BodyPolicy;

#[doc(hidden)]
pub fn body_bounds_requested(options: &crate::config::v2::schema::RuleOptions) -> bool {
    options
        .get("materializedBodies")
        .and_then(|value| value.decode::<BodyPolicy>().ok())
        .is_some_and(|policy| policy != BodyPolicy::Ignore)
}
