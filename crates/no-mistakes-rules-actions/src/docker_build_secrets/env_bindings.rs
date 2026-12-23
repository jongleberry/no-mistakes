//! Which variables of a step's `env:` hold a secret. The step overrides the job,
//! which overrides the workflow.

use super::options::CompiledOptions;
use super::secret_expr::{env_references, evaluate_secret_value};
use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

/// `true`: the variable holds a secret. `false`: a variable listed in
/// `secretNames` is bound to a literal.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct EnvBindings(BTreeMap<String, bool>);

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
            let secret = evaluate_secret_value(text, "", options).0.is_some()
                || references
                    .iter()
                    .any(|other| self.0.get(other) == Some(&true));
            if secret {
                layered.0.insert(name.to_owned(), true);
            } else if !text.contains("${{") && options.matches_secret_name(name) {
                layered.0.insert(name.to_owned(), false);
            } else {
                layered.0.remove(name);
            }
        }
        layered
    }

    /// A variable listed in `secretNames` holds a secret unless `env:` binds
    /// it to a literal.
    pub(super) fn holds_secret(&self, name: &str, options: &CompiledOptions) -> bool {
        self.0
            .get(name)
            .copied()
            .unwrap_or_else(|| options.matches_secret_name(name))
    }

    /// The first `${{ env.NAME }}` in `text` whose variable holds a secret.
    pub(super) fn secret_reference(&self, text: &str, options: &CompiledOptions) -> Option<String> {
        env_references(text)
            .into_iter()
            .find(|name| self.holds_secret(name, options))
    }
}
