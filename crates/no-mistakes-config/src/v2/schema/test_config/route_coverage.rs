pub use no_mistakes_rule_kernel::config::playwright::{
    RouteCoverageFramework, RouteCoverageHelper, RouteCoverageSource,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HttpClientHelper {
    pub module: String,
    pub export: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method_argument: Option<usize>,
    #[serde(default)]
    pub url_argument: usize,
}

impl HttpClientHelper {
    pub(crate) fn empty_field(&self) -> Option<&'static str> {
        [
            ("module", &self.module),
            ("export", &self.export),
            ("method", &self.method),
        ]
        .into_iter()
        .find_map(|(field, value)| value.is_empty().then_some(field))
    }
}
