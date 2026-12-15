use super::super::EmbeddedSqlOptions;
pub use crate::codebase::postgres_analysis::scans::{EmbeddedSqlRuleScan, EmbeddedSqlRuleScans};
use anyhow::Result;

pub(super) fn record(
    grouped: &mut EmbeddedSqlRuleScans,
    profile: EmbeddedSqlOptions,
    rule_id: &str,
    options: &super::EmbeddedSqlRuleOptions,
    annotation_seed: bool,
    non_ts_application: Option<&crate::config::v2::schema::RuleDef>,
    ratchet: Option<(
        &std::path::Path,
        &crate::config::v2::NoMistakesConfig,
        &crate::config::v2::schema::RuleDef,
    )>,
) -> Result<()> {
    let include = include(rule_id, options);
    let mut scan = EmbeddedSqlRuleScan::new(rule_id, &include, &options.exclude)?;
    scan.annotation_seed = annotation_seed;
    if let Some((root, config, rule)) = ratchet {
        scan.set_ratchet_scope(root, config, rule)?;
    }
    scan.non_ts_application = non_ts_application.cloned().map(std::sync::Arc::new);
    let scans = grouped.entry(profile).or_default();
    if !scans
        .iter()
        .any(|existing| existing.same_application(&scan))
    {
        scans.push(scan);
    }
    Ok(())
}

pub(super) use no_mistakes_postgres_engine::profiles::{include, supports_non_ts};

pub(super) fn configure_suppression_audit(scans: &mut EmbeddedSqlRuleScans, active: bool) {
    if active {
        for scan in scans.values_mut().flatten() {
            scan.suppression_audit = true;
        }
    }
}
