use crate::config::v2::validation_hooks::ConfigValidationHooks;
use anyhow::Result;
use no_mistakes_rule_kernel::config::postgres::RuntimeTableDeclaration;
use std::sync::OnceLock;

fn configurable_rule_ids() -> &'static [&'static str] {
    static IDS: OnceLock<Box<[&'static str]>> = OnceLock::new();
    IDS.get_or_init(|| {
        crate::codebase::rules::rule_ids::configurable_rule_ids()
            .collect::<Vec<_>>()
            .into_boxed_slice()
    })
}

fn validate_runtime_tables(declarations: &[RuntimeTableDeclaration]) -> Result<()> {
    no_mistakes_postgres_engine::catalog::RuntimeTablePatterns::compile(declarations).map(drop)
}

ctor::declarative::ctor! {
    // SAFETY: Registration stores a reference to an immutable static table through OnceLock.
    #[ctor(unsafe)]
    fn register_config_validation() {
        register();
    }
}

fn register() {
    crate::config::v2::register_validation_hooks(&CONFIG_VALIDATION_HOOKS);
}

static CONFIG_VALIDATION_HOOKS: ConfigValidationHooks = ConfigValidationHooks {
    configurable_rule_ids,
    validate_rule_options: crate::codebase::rules::validate_rule_options,
    validate_runtime_tables,
};
