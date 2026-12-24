use serde::Deserialize;

pub(super) const DEFAULT_CONFIG_NAMES: [&str; 3] =
    ["next.config.ts", "next.config.mjs", "next.config.js"];
pub(super) const DEFAULT_APP_ROOT: &str = "app";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub config_path: Option<String>,
    pub app_root: Option<String>,
    #[serde(default = "default_include_rewrites")]
    pub include_rewrites: bool,
    #[serde(default)]
    pub tracked_routes_only: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            config_path: None,
            app_root: None,
            include_rewrites: true,
            tracked_routes_only: false,
        }
    }
}

fn default_include_rewrites() -> bool {
    true
}
