//! Which variables of a step's `env:` hold a secret. The step overrides the job,
//! which overrides the workflow.

use super::expr_values::passes_secret;
use super::flag_value::is_test_value;
use super::options::CompiledOptions;
use super::secret_expr::env_references;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

/// Every name an `env:` sets. `Some(true)`: it holds a secret. `Some(false)`:
/// it is bound to a literal under a `secretNames` name, or to a test of a
/// secret. `None`: the value says nothing about it.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct EnvBindings(BTreeMap<String, Option<bool>>);

impl EnvBindings {
    /// These bindings with `mapping`'s `env:` on top.
    pub(super) fn layer(&self, mapping: &Mapping, options: &CompiledOptions) -> Self {
        let mut layered = self.clone();
        let Some(env) = mapping
            .get(Value::String("env".to_owned()))
            .and_then(Value::as_mapping)
        else {
            return layered;
        };
        for (name, value) in env {
            let Some(name) = name.as_str() else {
                continue;
            };
            let text = value.as_str().unwrap_or_default();
            let references = env_references(text);
            let secret = passes_secret(text, options)
                || references
                    .iter()
                    .any(|other| self.holds_secret(other, options));
            let holds = if secret {
                Some(true)
            } else if is_test_value(text)
                || (!text.contains("${{") && options.matches_secret_name(name))
            {
                Some(false)
            } else {
                None
            };
            layered.0.insert(name.to_owned(), holds);
        }
        layered
    }

    /// A variable listed in `secretNames` holds a secret unless `env:` binds
    /// it to a literal or to a test.
    pub(super) fn holds_secret(&self, name: &str, options: &CompiledOptions) -> bool {
        self.0
            .get(name)
            .copied()
            .flatten()
            .unwrap_or_else(|| options.matches_secret_name(name))
    }

    /// An `env:` sets `name`, so it is exported to the step's commands.
    pub(super) fn sets(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// The first `${{ env.NAME }}` in `text` whose variable holds a secret.
    pub(super) fn secret_reference(&self, text: &str, options: &CompiledOptions) -> Option<String> {
        env_references(text)
            .into_iter()
            .find(|name| self.holds_secret(name, options))
    }
}
