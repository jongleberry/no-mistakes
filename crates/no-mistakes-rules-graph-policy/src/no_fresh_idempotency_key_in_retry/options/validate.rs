//! Validation helpers for `no-fresh-idempotency-key-in-retry` options.

use super::{
    CompiledOptions, Options, ProducerInput, ProducerTarget, RetryInput, RetryTarget, RULE_ID,
};
use anyhow::{bail, Result};
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeSet;

const MAX_CALLBACK_ARGUMENT: usize = 32;

fn valid_path(path: &str) -> bool {
    path.split('.')
        .all(|part| !part.is_empty() && oxc_syntax::identifier::is_identifier_name(part))
}

pub fn validate(options: &Options) -> Result<CompiledOptions> {
    let retries = validate_retries(&options.retries)?;
    let producers = validate_producers(&options.producers)?;
    let key_fields = validate_names("keyFields", &options.key_fields, false)?;
    let key_headers_lower = validate_names("keyHeaders", &options.key_headers, true)?;
    if key_fields.is_empty() && key_headers_lower.is_empty() {
        bail!(
            "{RULE_ID}: configure at least one entry in `options.keyFields` or `options.keyHeaders`"
        );
    }
    Ok(CompiledOptions {
        retries,
        producers,
        key_fields,
        key_headers_lower,
    })
}

fn validate_retries(inputs: &[RetryInput]) -> Result<Vec<RetryTarget>> {
    if inputs.is_empty() {
        bail!("{RULE_ID}: options.retries must contain at least one retry helper");
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(inputs.len());
    for (index, item) in inputs.iter().enumerate() {
        let (module, export) = (item.module.trim(), item.export.trim());
        if module.is_empty() || !valid_path(export) {
            bail!("{RULE_ID}: options.retries[{index}] requires a non-empty `module` and a dotted identifier path for `export`");
        }
        let callback_argument = item.callback_argument.unwrap_or(0);
        if callback_argument >= MAX_CALLBACK_ARGUMENT {
            bail!(
                "{RULE_ID}: options.retries[{index}].callbackArgument must be less than {MAX_CALLBACK_ARGUMENT}"
            );
        }
        let callback_property = match item.callback_property.as_deref() {
            Some(prop) => {
                let trimmed = prop.trim();
                if trimmed.is_empty() {
                    bail!(
                        "{RULE_ID}: options.retries[{index}].callbackProperty must be non-empty when set"
                    );
                }
                Some(trimmed.to_owned())
            }
            None => None,
        };
        if !seen.insert((module.to_owned(), export.to_owned())) {
            bail!("{RULE_ID}: options.retries lists `{module}` export `{export}` more than once");
        }
        out.push(RetryTarget {
            module: module.to_owned(),
            export: export.to_owned(),
            callback_argument,
            callback_property,
        });
    }
    Ok(out)
}

fn validate_producers(inputs: &[ProducerInput]) -> Result<Vec<ProducerTarget>> {
    if inputs.is_empty() {
        bail!("{RULE_ID}: options.producers must contain at least one fresh-value producer");
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(inputs.len());
    for (index, item) in inputs.iter().enumerate() {
        let producer = match (
            item.global.as_deref(),
            item.module.as_deref(),
            item.export.as_deref(),
        ) {
            (Some(global), None, None) => {
                let trimmed = global.trim();
                if !valid_path(trimmed) {
                    bail!(
                        "{RULE_ID}: options.producers[{index}].global must be a non-empty dotted path"
                    );
                }
                let trimmed = match trimmed.split_once('.') {
                    Some(("globalThis" | "window" | "self", rest)) => rest,
                    _ => trimmed,
                };
                if !seen.insert((String::new(), trimmed.to_owned())) {
                    bail!("{RULE_ID}: options.producers lists global `{trimmed}` more than once");
                }
                ProducerTarget::Global(trimmed.to_owned())
            }
            (None, Some(module), Some(export)) => {
                let (module, export) = (module.trim(), export.trim());
                if module.is_empty() || !valid_path(export) {
                    bail!(
                        "{RULE_ID}: options.producers[{index}] requires a non-empty `module` and a dotted identifier path for `export`"
                    );
                }
                if !seen.insert((module.to_owned(), export.to_owned())) {
                    bail!(
                        "{RULE_ID}: options.producers lists `{module}` export `{export}` more than once"
                    );
                }
                ProducerTarget::Module {
                    module: module.to_owned(),
                    export: export.to_owned(),
                }
            }
            _ => bail!(
                "{RULE_ID}: options.producers[{index}] must set either `global` or both `module` and `export`"
            ),
        };
        out.push(producer);
    }
    Ok(out)
}

fn validate_names(field: &str, values: &[String], lowercase: bool) -> Result<FxHashSet<String>> {
    let mut out = FxHashSet::default();
    for (index, value) in values.iter().enumerate() {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("{RULE_ID}: options.{field}[{index}] must be non-empty");
        }
        let normalized = if lowercase {
            trimmed.to_ascii_lowercase()
        } else {
            trimmed.to_owned()
        };
        if !out.insert(normalized) {
            bail!("{RULE_ID}: options.{field} lists `{trimmed}` more than once");
        }
    }
    Ok(out)
}
