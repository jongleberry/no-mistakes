use super::display_config_path;
use super::ValidationContext;
use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use std::path::Path;

pub(super) fn validate(rule: &RuleDef, context: &ValidationContext<'_>) -> Result<()> {
    let Some(base) = context
        .config
        .allow_shrink_base
        .as_deref()
        .filter(|base| !base.trim().is_empty())
    else {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires check --base <ref> so the allow list can be compared with the merge base",
        ));
    };
    let Some(loaded) = context.config.loaded_config_path.0.as_deref() else {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires a loaded config file",
        ));
    };
    reject_outside_loaded_file(rule, context, loaded)?;
    no_mistakes_rule_kernel::allow_shrink::read_config_at_merge_base(context.root, loaded, base)
        .map_err(|error| {
            invalid(
                &rule.rule,
                option("allowOnlyShrinks"),
                format!("cannot read the base config ({error:#})"),
            )
        })?;
    Ok(())
}

fn reject_outside_loaded_file(
    rule: &RuleDef,
    context: &ValidationContext<'_>,
    loaded: &Path,
) -> Result<()> {
    let Some(index) = context
        .config
        .rules
        .iter()
        .position(|candidate| std::ptr::eq(candidate, rule))
    else {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "is not in the loaded config file",
        ));
    };
    let key = ConfigPath::default().key("rules").index(index);
    match context.config.config_provenance.origin(&key) {
        Some((origin, _)) if same_file(origin, loaded) => Ok(()),
        Some((origin, _)) => {
            let fragment = display_config_path(context.root, origin);
            Err(invalid(
                &rule.rule,
                option("allowOnlyShrinks"),
                format!("is set in {fragment}, outside the loaded config file"),
            ))
        }
        None => Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "is not in the loaded config file",
        )),
    }
}

fn same_file(left: &Path, right: &Path) -> bool {
    crate::codebase::ts_resolver::normalize_path(left)
        == crate::codebase::ts_resolver::normalize_path(right)
}
