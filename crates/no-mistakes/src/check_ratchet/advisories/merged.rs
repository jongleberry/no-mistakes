use super::{relative_slash_path, BaselineSite, CheckFactMap, NoMistakesConfig, Path, RuleFinding};
use crate::check_ratchet::REQUIRED_PREDICATE_OWNER_PROFILE;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn allow_profiles(config: &NoMistakesConfig, finding: &RuleFinding) -> BTreeSet<String> {
    if finding.rule == no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY {
        config.unused_allow_policies.profiles(finding)
    } else {
        BTreeSet::new()
    }
}

pub(super) fn expand(
    root: &Path,
    facts: &CheckFactMap,
    sites: Vec<BaselineSite>,
) -> Vec<BaselineSite> {
    let Some(sink) = &facts.baseline_sql_gaps else {
        return sites;
    };
    if sink.merged_finding_owners.is_empty() {
        return sites;
    }
    let mut expanded = Vec::with_capacity(sites.len());
    for site in sites {
        let owners = site
            .line
            .zip(site.message.as_ref())
            .and_then(|(line, message)| {
                let rule = site.kind.strip_prefix("advisory:")?;
                sink.merged_finding_owners.get(&(
                    rule.to_owned(),
                    site.file.clone(),
                    line,
                    message.clone(),
                ))
            });
        let Some(owners) = owners else {
            expanded.push(site);
            continue;
        };
        let mut counts = BTreeMap::new();
        for (path, _) in owners.iter() {
            *counts.entry(path).or_insert(0) += 1;
        }
        for (path, count) in counts {
            let mut attributed = site.clone();
            let file = relative_slash_path(root, path);
            attributed
                .analysis_profiles
                .insert(format!("{REQUIRED_PREDICATE_OWNER_PROFILE}{file}"));
            expanded.extend(std::iter::repeat_n(attributed, count));
        }
    }
    expanded
}
