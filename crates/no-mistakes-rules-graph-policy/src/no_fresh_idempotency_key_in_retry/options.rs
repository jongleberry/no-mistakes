//! Options schema for `no-fresh-idempotency-key-in-retry`.

#[cfg(test)]
mod tests;
mod validate;

use no_mistakes_core::fx::FxHashSet;
use serde::Deserialize;

pub use validate::validate;

pub const RULE_ID: &str = "no-fresh-idempotency-key-in-retry";

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub retries: Vec<RetryInput>,
    pub producers: Vec<ProducerInput>,
    pub key_fields: Vec<String>,
    pub key_headers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RetryInput {
    pub module: String,
    pub export: String,
    #[serde(default)]
    pub callback_argument: Option<usize>,
    #[serde(default)]
    pub callback_property: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ProducerInput {
    #[serde(default)]
    pub global: Option<String>,
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub export: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryTarget {
    pub module: String,
    pub export: String,
    pub callback_argument: usize,
    pub callback_property: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProducerTarget {
    Global(String),
    Module { module: String, export: String },
}

#[derive(Debug, Clone)]
pub struct CompiledOptions {
    pub retries: Vec<RetryTarget>,
    pub producers: Vec<ProducerTarget>,
    pub key_fields: FxHashSet<String>,
    pub key_headers_lower: FxHashSet<String>,
}

impl CompiledOptions {
    pub fn matches_field(&self, name: &str) -> bool {
        self.key_fields.contains(name)
    }

    pub fn matches_header(&self, name: &str) -> bool {
        self.key_headers_lower.contains(&name.to_ascii_lowercase())
    }

    pub fn module_specifiers(&self) -> impl Iterator<Item = String> + '_ {
        self.retries.iter().map(|retry| retry.module.clone()).chain(
            self.producers.iter().filter_map(|producer| match producer {
                ProducerTarget::Module { module, .. } => Some(module.clone()),
                ProducerTarget::Global(_) => None,
            }),
        )
    }
}
