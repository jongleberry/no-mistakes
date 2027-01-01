use super::{collect, scans, NoMistakesConfig, Path, Result, PREPARED_EMBEDDED_SQL_RULE_IDS};

pub fn assign_prepared_embedded_sql_options(
    config: &NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    assign(config, plan, None)
}

pub(crate) fn assign_check_embedded_sql_options(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    assign(config, plan, config.baseline_ratchet.as_ref().map(|_| root))
}

fn assign(
    config: &NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
    ratchet_root: Option<&Path>,
) -> Result<()> {
    let (options, annotation, mut ids) = collect::configured_embedded_sql_scans(
        config,
        PREPARED_EMBEDDED_SQL_RULE_IDS,
        ratchet_root,
    )?;
    plan.embedded_sql = !options.is_empty();
    scans::configure_suppression_audit(&mut ids, config.audits_disable_directives());
    plan.baseline_ratchet = ratchet_root.is_some();
    plan.embedded_sql_head_calls_only =
        super::head_calls_only_profiles(&options, &annotation, &ids);
    plan.embedded_sql_options = options;
    plan.embedded_sql_rule_ids = ids;
    Ok(())
}
