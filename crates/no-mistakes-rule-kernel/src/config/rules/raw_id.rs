use super::RuleDef;
use serde::Deserialize;

/// ID projection for serde readers that must retain raw option entries.
#[derive(Default, Deserialize)]
pub struct RawRuleId {
    #[serde(default, alias = "repository")]
    pub rule: String,
}

impl RuleDef {
    /// Authored ID fields for readers that run before scope normalization.
    pub const ID_KEYS: [&'static str; 2] = ["rule", "repository"];

    pub fn raw_id(entry: &serde_yaml::Value) -> Option<&str> {
        Self::id_field(entry.as_mapping()?).map(|(_, id)| id)
    }

    pub fn id_field(entry: &serde_yaml::Mapping) -> Option<(&'static str, &str)> {
        Self::ID_KEYS
            .into_iter()
            .find_map(|key| Some((key, entry.get(key)?.as_str()?)))
    }
}
