use super::{
    AllowAudit, DisableDirectivePolicy, NoMistakesConfig, Path, RuleFinding, SourceStore, RULE_ID,
};
use crate::codebase::rules::{
    package_json_registry_only, path_filter::RulePathFilter, target_roots_with_inferred,
};
use anyhow::Result;

pub fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<Vec<RuleFinding>> {
    let mut out = Vec::new();
    if config.missing_allow_audit_scope_incomplete || !sources.inventory_is_complete() {
        return Ok(out);
    }
    // A sparse or locally deleted tracked file can still satisfy an exclusion.
    let missing = std::cell::LazyCell::new(|| {
        let indexed = session.visible_paths(root).git_index_paths_for(root);
        indexed
            .iter()
            .filter(|path| sources.inventory().id_for_normalized_path(path).is_none())
            .cloned()
            .collect::<Vec<_>>()
    });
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
        // Registry checks also diagnose missing lockfiles. Only count paths
        // selected by the original includes before applying exclusions.
        let mut checked_paths = Vec::new();
        if rule.rule == package_json_registry_only::RULE_ID {
            let options: package_json_registry_only::Options = rule.try_rule_options()?;
            if let Some(lockfile) = options.lockfile {
                let scope = RulePathFilter::new_with_inferred(root, config, &probe, &mut inferred)?;
                checked_paths.extend(
                    target_roots_with_inferred(root, config, rule, &mut inferred)
                        .into_iter()
                        .map(|base| base.join(&lockfile))
                        .filter(|path| scope.is_match(path)),
                );
            }
        }
        if !missing.is_empty() {
            let scope = RulePathFilter::new_with_inferred(root, config, &probe, &mut inferred)?;
            if missing.iter().any(|path| scope.is_match(path)) {
                continue;
            }
        }
        for (index, pattern) in rule.exclude.iter().enumerate() {
            probe.include = vec![pattern.clone()];
            let filter = RulePathFilter::new_with_inferred(root, config, &probe, &mut inferred)?;
            if sources
                .inventory()
                .paths()
                .iter()
                .chain(&checked_paths)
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
