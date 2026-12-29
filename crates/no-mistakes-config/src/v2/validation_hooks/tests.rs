use super::{
    configurable_rule_ids_with, validate_rule_options_with, validate_runtime_tables_with,
    ConfigValidationHooks, NoMistakesConfig, RuleOptionLocationLookup,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::postgres::RuntimeTableDeclaration;
use std::path::Path;

fn sample_ids() -> &'static [&'static str] {
    &["sample-rule"]
}

fn reject_options(
    _root: &Path,
    _path: &Path,
    _config: &NoMistakesConfig,
    _location: RuleOptionLocationLookup<'_>,
) -> Result<()> {
    anyhow::bail!("options hook invoked")
}

fn reject_tables(_declarations: &[RuntimeTableDeclaration]) -> Result<()> {
    anyhow::bail!("runtime tables hook invoked")
}

static TEST_HOOKS: ConfigValidationHooks = ConfigValidationHooks {
    configurable_rule_ids: sample_ids,
    validate_rule_options: reject_options,
    validate_runtime_tables: reject_tables,
};

#[test]
fn hooks_are_noops_when_absent_and_dispatch_when_registered() {
    let config = NoMistakesConfig::default();
    let root = Path::new(".");
    let path = Path::new(".no-mistakes.yml");

    assert_eq!(configurable_rule_ids_with(None), None);
    assert!(validate_rule_options_with(None, root, path, &config, &|_| None).is_ok());
    assert!(validate_runtime_tables_with(None, &[]).is_ok());

    assert_eq!(
        configurable_rule_ids_with(Some(&TEST_HOOKS)),
        Some(sample_ids())
    );
    assert!(
        validate_rule_options_with(Some(&TEST_HOOKS), root, path, &config, &|_| None)
            .unwrap_err()
            .to_string()
            .contains("options hook invoked")
    );
    assert!(validate_runtime_tables_with(Some(&TEST_HOOKS), &[])
        .unwrap_err()
        .to_string()
        .contains("runtime tables hook invoked"));
}
