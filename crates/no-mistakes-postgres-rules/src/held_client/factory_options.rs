use super::options::{normalize_module_key, TransactionHelperOption, TransactionHelperSlots};
use super::RULE_ID;
use anyhow::{bail, Result};
use rustc_hash::FxHashMap;
use serde::Deserialize;

pub const DEFAULT_TRANSACTION_FACTORY_END_METHODS: &[&str] = &["commit", "rollback"];

pub(super) fn compile_transaction_helpers(
    entries: &[TransactionHelperOption],
) -> Result<FxHashMap<(String, String), TransactionHelperSlots>> {
    let mut map = FxHashMap::default();
    for entry in entries {
        let module = entry.module.trim();
        let export = entry.export.trim();
        if module.is_empty() || export.is_empty() {
            bail!("{RULE_ID}: options.transactionHelpers needs a non-empty module and export");
        }
        if entry.pool_argument == Some(entry.callback_argument) {
            bail!(
                "{RULE_ID}: options.transactionHelpers callbackArgument and poolArgument must be different for `{module}#{export}`"
            );
        }
        let key = (normalize_module_key(module).to_owned(), export.to_owned());
        let slots = TransactionHelperSlots {
            callback_argument: entry.callback_argument,
            pool_argument: entry.pool_argument,
        };
        if map.insert(key, slots).is_some() {
            bail!("{RULE_ID}: options.transactionHelpers lists `{module}#{export}` more than once");
        }
    }
    Ok(map)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TransactionFactoryOption {
    /// Shared default pool for repository wrappers.
    #[serde(default)]
    pub pool: Option<String>,
    pub module: String,
    pub export: String,
    #[serde(default)]
    pub pool_argument: Option<usize>,
    #[serde(default)]
    pub end_methods: Option<Vec<String>>,
    /// Disposing the handle rolls its transaction back.
    #[serde(default)]
    pub rollback_on_dispose: bool,
    /// The handle's property that holds the client the transaction runs on.
    #[serde(default)]
    pub client_property: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledTransactionFactory {
    pub pool: Option<String>,
    pub pool_argument: Option<usize>,
    pub end_methods: Vec<String>,
    pub rollback_on_dispose: bool,
    pub client_property: Option<String>,
}

pub(crate) fn compile_transaction_factories(
    rule_id: &str,
    entries: &[TransactionFactoryOption],
) -> Result<FxHashMap<(String, String), CompiledTransactionFactory>> {
    let mut map = FxHashMap::default();
    for entry in entries {
        let module = entry.module.trim();
        let export = entry.export.trim();
        if module.is_empty() || export.is_empty() {
            bail!("{rule_id}: options.transactionFactories needs a non-empty module and export");
        }
        let pool = entry.pool.as_deref().map(str::trim);
        if pool == Some("") {
            bail!("{rule_id}: options.transactionFactories pool must be non-empty for `{module}#{export}`");
        }
        let end_methods = normalize_end_methods(rule_id, entry.end_methods.as_deref())?;
        let client_property = entry.client_property.as_deref().map(str::trim);
        if client_property == Some("") {
            bail!("{rule_id}: options.transactionFactories clientProperty must be non-empty");
        }
        let key = (normalize_module_key(module).to_owned(), export.to_owned());
        let compiled = CompiledTransactionFactory {
            pool: pool.map(str::to_owned),
            pool_argument: entry.pool_argument,
            end_methods,
            rollback_on_dispose: entry.rollback_on_dispose,
            client_property: client_property.map(str::to_owned),
        };
        if map.insert(key, compiled).is_some() {
            bail!(
                "{rule_id}: options.transactionFactories lists `{module}#{export}` more than once"
            );
        }
    }
    Ok(map)
}

pub fn normalize_end_methods(rule_id: &str, methods: Option<&[String]>) -> Result<Vec<String>> {
    let mut out: Vec<String> = match methods {
        Some(list) => {
            let mut parsed = Vec::with_capacity(list.len());
            for item in list {
                let trimmed = item.trim();
                if trimmed.is_empty() {
                    bail!(
                        "{rule_id}: options.transactionFactories endMethods entries must be non-empty"
                    );
                }
                parsed.push(trimmed.to_owned());
            }
            parsed
        }
        None => DEFAULT_TRANSACTION_FACTORY_END_METHODS
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
    };
    out.sort();
    out.dedup();
    Ok(out)
}
