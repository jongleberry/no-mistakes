use super::ValidationContext;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option};

/// `allowOnlyShrinks` works wherever the application is declared: the root
/// config or any auto-discovered fragment. Validation only proves that the
/// comparison can run (a base was given and it has a merge base with HEAD);
/// the rule reads the base files once and fails the run if one is unreadable.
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
    no_mistakes_rule_kernel::allow_shrink::probe_merge_base(context.root, base).map_err(|error| {
        invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            format!("cannot read the base config ({error:#})"),
        )
    })
}
