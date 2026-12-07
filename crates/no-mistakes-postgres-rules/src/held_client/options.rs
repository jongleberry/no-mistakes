use super::RULE_ID;
use anyhow::{bail, Result};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub transaction_helpers: Vec<TransactionHelperOption>,
    pub extra_modules: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TransactionHelperOption {
    pub module: String,
    pub export: String,
    pub callback_argument: usize,
    pub pool_argument: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionHelperSlots {
    pub callback_argument: usize,
    pub pool_argument: usize,
}

#[derive(Debug, Clone)]
pub struct CompiledOptions {
    pub transaction_helpers: FxHashMap<(String, String), TransactionHelperSlots>,
    pub pool_modules: FxHashSet<String>,
}

impl CompiledOptions {
    pub fn is_pool_module(&self, module: &str) -> bool {
        self.pool_modules.contains(module)
    }

    pub fn lookup_transaction_helper(
        &self,
        module: &str,
        export: &str,
    ) -> Option<TransactionHelperSlots> {
        let normalized = normalize_module_key(module);
        self.transaction_helpers
            .get(&(normalized.to_owned(), export.to_owned()))
            .copied()
    }
}

pub fn compile_options(options: &Options) -> Result<CompiledOptions> {
    let mut transaction_helpers = FxHashMap::default();
    for entry in &options.transaction_helpers {
        let module = entry.module.trim();
        let export = entry.export.trim();
        if module.is_empty() || export.is_empty() {
            bail!("{RULE_ID}: options.transactionHelpers needs a non-empty module and export");
        }
        if entry.callback_argument == entry.pool_argument {
            bail!(
                "{RULE_ID}: options.transactionHelpers callbackArgument and poolArgument must be different for `{module}#{export}`"
            );
        }
        let key = (normalize_module_key(module).to_owned(), export.to_owned());
        let slots = TransactionHelperSlots {
            callback_argument: entry.callback_argument,
            pool_argument: entry.pool_argument,
        };
        if transaction_helpers.insert(key, slots).is_some() {
            bail!("{RULE_ID}: options.transactionHelpers lists `{module}#{export}` more than once");
        }
    }

    let mut pool_modules = FxHashSet::default();
    pool_modules.insert("pg".to_owned());
    for module in &options.extra_modules {
        let trimmed = module.trim();
        if trimmed.is_empty() {
            bail!("{RULE_ID}: options.extraModules entries must be non-empty");
        }
        pool_modules.insert(trimmed.to_owned());
    }

    Ok(CompiledOptions {
        transaction_helpers,
        pool_modules,
    })
}

pub(crate) fn normalize_module_key(module: &str) -> &str {
    module.strip_prefix("./").unwrap_or(module)
}
