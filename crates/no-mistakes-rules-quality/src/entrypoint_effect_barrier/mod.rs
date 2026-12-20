//! Configured entrypoint-to-effect barrier policy types.
use serde::Deserialize;

pub use super::query_reached_per_item::Allowance;

pub const RULE_ID: &str = "entrypoint-effect-barrier";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Barrier {
    pub module: String,
    pub export: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub entrypoints: Vec<String>,
    pub effects: Vec<String>,
    pub barriers: Vec<Barrier>,
    pub allow: Vec<Allowance>,
}

#[cfg(test)]
mod tests {
    use super::Options;

    #[test]
    fn options_decode_full_yaml() {
        let options: Options = serde_yaml::from_str(
            "entrypoints: [\"src/handlers/**\"]\neffects: [postgres]\nbarriers:\n  - module: src/gate\n    export: gated\nallow: []\n",
        )
        .unwrap();
        assert_eq!(options.entrypoints, ["src/handlers/**"]);
        assert_eq!(options.effects, ["postgres"]);
        assert_eq!(options.barriers.len(), 1);
        assert_eq!(options.barriers[0].module, "src/gate");
        assert_eq!(options.barriers[0].export, "gated");
    }

    #[test]
    fn options_default_decode_is_empty() {
        let options: Options = serde_yaml::from_str("{}").unwrap();
        assert!(options.entrypoints.is_empty());
        assert!(options.effects.is_empty());
        assert!(options.barriers.is_empty());
        assert!(options.allow.is_empty());
    }

    #[test]
    fn options_reject_unknown_fields() {
        assert!(serde_yaml::from_str::<Options>("unknownKey: 1").is_err());
        assert!(serde_yaml::from_str::<Options>(
            "barriers:\n  - module: m\n    export: e\n    extra: 1\n"
        )
        .is_err());
    }
}
