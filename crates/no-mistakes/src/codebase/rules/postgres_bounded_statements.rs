pub const RULE_ID: &str = "postgres-bounded-statements";

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BodyPolicy {
    Ignore,
    #[serde(alias = "require-bound")]
    Advise,
    Report,
}

#[doc(hidden)]
pub fn body_bounds_requested(options: &crate::config::v2::schema::RuleOptions) -> bool {
    options
        .get("materializedBodies")
        .and_then(|value| value.decode::<BodyPolicy>().ok())
        .is_some_and(|policy| policy != BodyPolicy::Ignore)
}
