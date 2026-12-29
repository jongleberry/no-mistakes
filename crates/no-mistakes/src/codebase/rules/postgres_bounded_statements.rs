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
pub fn body_bounds_requested(options: &serde_yaml::Value) -> bool {
    options
        .get("materializedBodies")
        .and_then(|value| serde_yaml::from_value::<BodyPolicy>(value.clone()).ok())
        .is_some_and(|policy| policy != BodyPolicy::Ignore)
}
