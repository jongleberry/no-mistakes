use super::factory_options::{compile_transaction_factories, compile_transaction_helpers};
pub use super::factory_options::{
    normalize_end_methods, CompiledTransactionFactory, TransactionFactoryOption,
    DEFAULT_TRANSACTION_FACTORY_END_METHODS,
};
use super::RULE_ID;
use anyhow::{bail, Result};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;

pub const DEFAULT_EXTERNAL_MODULES: &[&str] = &[
    "bullmq",
    "ioredis",
    "redis",
    "@valkey/valkey-glide",
    "@aws-sdk/client-s3",
    "openai",
];

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub pool_constructors: Vec<String>,
    pub global_pools: Vec<String>,
    pub checkout_methods: Vec<String>,
    pub transaction_methods: Vec<String>,
    pub raw_query_methods: Vec<String>,
    pub transaction_helpers: Vec<TransactionHelperOption>,
    pub transaction_factories: Vec<TransactionFactoryOption>,
    pub extra_modules: Vec<String>,
    pub external_modules: Vec<String>,
    pub allow_modules: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TransactionHelperOption {
    pub module: String,
    pub export: String,
    pub callback_argument: usize,
    #[serde(default)]
    pub pool_argument: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionHelperSlots {
    pub callback_argument: usize,
    pub pool_argument: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ExemptExternal {
    Module(String),
    BunRedis,
}

#[derive(Debug, Clone)]
pub struct CompiledOptions {
    pub pool_constructors: Vec<String>,
    pub global_pools: Vec<String>,
    pub checkout_methods: Vec<String>,
    pub transaction_methods: Vec<String>,
    pub raw_query_methods: Vec<String>,
    pub transaction_helpers: FxHashMap<(String, String), TransactionHelperSlots>,
    pub transaction_factories: FxHashMap<(String, String), CompiledTransactionFactory>,
    pub pool_modules: FxHashSet<String>,
    pub external_modules: FxHashSet<String>,
    pub(super) bun_redis_external: bool,
    pub(super) allow_modules: Vec<String>,
    pub(super) exempt_external_modules: Vec<Option<ExemptExternal>>,
}

impl CompiledOptions {
    pub(super) fn is_constructor(&self, path: &str) -> bool {
        matches!(path, "Pool" | "default.Pool")
            || self.pool_constructors.iter().any(|name| name == path)
    }

    pub(super) fn checkout(&self, method: &str) -> bool {
        method == "connect" || self.checkout_methods.iter().any(|name| name == method)
    }

    pub(super) fn pool_method(&self, method: &str) -> bool {
        method == "query"
            || self.checkout(method)
            || self
                .raw_query_methods
                .iter()
                .chain(&self.transaction_methods)
                .any(|name| name == method)
    }

    pub fn is_pool_module(&self, module: &str) -> bool {
        self.pool_modules.contains(module)
    }

    pub fn is_external_module(&self, module: &str) -> bool {
        self.external_modules.contains(module)
    }

    pub fn is_bun_redis_external(&self) -> bool {
        self.bun_redis_external || self.external_modules.contains("bun")
    }

    pub fn lookup_transaction_helper(
        &self,
        module: &str,
        export: &str,
    ) -> Option<TransactionHelperSlots> {
        let key = (normalize_module_key(module).to_owned(), export.to_owned());
        self.transaction_helpers.get(&key).copied()
    }

    pub fn lookup_transaction_factory(
        &self,
        module: &str,
        export: &str,
    ) -> Option<&CompiledTransactionFactory> {
        let key = (normalize_module_key(module).to_owned(), export.to_owned());
        self.transaction_factories.get(&key)
    }
}

pub fn compile_options(options: &Options) -> Result<CompiledOptions> {
    let transaction_helpers = compile_transaction_helpers(&options.transaction_helpers)?;
    let transaction_factories =
        compile_transaction_factories(RULE_ID, &options.transaction_factories)?;
    let mut pool_modules = FxHashSet::default();
    pool_modules.insert("pg".to_owned());
    for module in &options.extra_modules {
        pool_modules.insert(validate_module_entry(module, "extraModules")?.to_owned());
    }
    let mut external_modules: FxHashSet<String> = DEFAULT_EXTERNAL_MODULES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for module in &options.external_modules {
        external_modules.insert(validate_module_entry(module, "externalModules")?.to_owned());
    }
    for pool_mod in &pool_modules {
        external_modules.remove(pool_mod);
    }
    let mut bun_redis_external = !pool_modules.contains("bun");
    let exempt_external_modules = options
        .allow_modules
        .iter()
        .map(|module| {
            let module = validate_module_entry(module, "allowModules")?;
            Ok(if external_modules.contains(module) {
                Some(ExemptExternal::Module(module.to_owned()))
            } else if module == "bun" && bun_redis_external {
                Some(ExemptExternal::BunRedis)
            } else {
                None
            })
        })
        .collect::<Result<Vec<_>>>()?;
    for exempt in exempt_external_modules.iter().flatten() {
        match exempt {
            ExemptExternal::Module(module) => {
                external_modules.remove(module);
                if module == "bun" {
                    bun_redis_external = false;
                }
            }
            ExemptExternal::BunRedis => bun_redis_external = false,
        }
    }
    Ok(CompiledOptions {
        pool_constructors: options.pool_constructors.clone(),
        global_pools: options.global_pools.clone(),
        checkout_methods: options.checkout_methods.clone(),
        transaction_methods: options.transaction_methods.clone(),
        raw_query_methods: options.raw_query_methods.clone(),
        transaction_helpers,
        transaction_factories,
        pool_modules,
        external_modules,
        bun_redis_external,
        allow_modules: options
            .allow_modules
            .iter()
            .map(|module| module.trim().to_owned())
            .collect(),
        exempt_external_modules,
    })
}

fn validate_module_entry<'a>(module: &'a str, field: &str) -> Result<&'a str> {
    let trimmed = module.trim();
    if trimmed.is_empty() {
        bail!("{RULE_ID}: options.{field} entries must be non-empty");
    }
    Ok(trimmed)
}

pub(crate) fn normalize_module_key(module: &str) -> &str {
    module.strip_prefix("./").unwrap_or(module)
}
