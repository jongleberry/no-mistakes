use super::{
    AllowAudit, DisableDirectivePolicy, NoMistakesConfig, Path, RuleFinding, SourceStore, RULE_ID,
};
use crate::codebase::rules::path_filter::RulePathFilter;
use anyhow::Result;

pub fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut out = Vec::new();
    if config.missing_allow_audit_scope_incomplete || !sources.inventory_is_complete() {
        return Ok(out);
    }
    for rule in &config.rules {
        if !rule.enabled
            || rule.exclude.is_empty()
            || !config.rule_has_effective_target(rule)
            || config.effective_unused_allow_policy(rule) == DisableDirectivePolicy::Ignore
        {
            continue;
        }
        let audit = AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "exclude",
            rule.exclude.len(),
        );
        let mut inferred = sources.inferred_roots_for_projects(
            root,
            rule.projects
                .iter()
                .filter_map(|name| config.projects.get(name)),
        );
        // Probe each exclusion positively, before exclusions remove files. The
        // normal filter handles both repository and project relative paths.
        let mut probe = rule.clone();
        probe.exclude.clear();
        for (index, pattern) in rule.exclude.iter().enumerate() {
            probe.include = vec![pattern.clone()];
            let filter = RulePathFilter::new_with_inferred(root, config, &probe, &mut inferred)?;
            if sources
                .inventory()
                .paths()
                .iter()
                .any(|path| filter.is_match(path))
            {
                continue;
            }
            let finding = audit.anchor.emit(
                RULE_ID, audit.anchor.exclude_line(index),
                format!("stale {} exclude entry `{pattern}` matched no visible file; remove the unused glob", rule.rule),
                Some(rule.rule.clone()), Some(pattern.clone()),
            );
            audit.policies.record(&finding, audit.policy);
            if let Some(profile) = &audit.baseline_profile {
                audit.policies.record_profile(&finding, profile);
            }
            out.push(finding);
        }
    }
    Ok(out)
}
