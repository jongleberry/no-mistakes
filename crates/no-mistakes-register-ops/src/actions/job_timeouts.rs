use anyhow::Result;
use no_mistakes_core::codebase::rules::host::{validate_allow_shrink, ValidationContext};
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::validate_options::{invalid, option};

pub(super) fn validate(rule: &RuleDef, context: &ValidationContext<'_>) -> Result<()> {
    let options: no_mistakes_rules_actions::job_timeouts::Options = rule.strict_rule_options()?;
    if options.allow_only_shrinks && options.max_minutes.is_none() {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires maxMinutes",
        ));
    }
    if options.allow_only_shrinks && context.config.allow_shrink_check {
        validate_allow_shrink(rule, context)?;
    }
    if options.max_minutes == Some(0) {
        return Err(invalid(
            &rule.rule,
            option("maxMinutes"),
            "must be positive",
        ));
    }
    for (index, entry) in options.allow.iter().enumerate() {
        let path = option("allow").index(index);
        if !entry
            .job
            .rsplit_once('#')
            .is_some_and(|(file, job)| !file.trim().is_empty() && !job.trim().is_empty())
        {
            return Err(invalid(
                &rule.rule,
                path.key("job"),
                "must select a job as workflow-path#job-id",
            ));
        }
        if entry.max_minutes == Some(0) {
            return Err(invalid(
                &rule.rule,
                path.key("maxMinutes"),
                "must be positive",
            ));
        }
    }
    Ok(())
}
