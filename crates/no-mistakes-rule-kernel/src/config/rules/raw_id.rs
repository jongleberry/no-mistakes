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

    pub fn raw_id<'a>(read: impl Fn(&str) -> Option<&'a str>) -> Option<&'a str> {
        Self::id_field(read).map(|(_, id)| id)
    }

    pub fn id_field<'a>(read: impl Fn(&str) -> Option<&'a str>) -> Option<(&'static str, &'a str)> {
        Self::ID_KEYS
            .into_iter()
            .find_map(|key| read(key).map(|id| (key, id)))
    }
}
