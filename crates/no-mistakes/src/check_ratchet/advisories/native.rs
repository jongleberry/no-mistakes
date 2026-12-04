use super::{detail, fingerprint, without_helper_lines, BaselineSite, CheckFactMap};
use std::collections::BTreeSet;

pub(super) fn expand_findings(facts: &CheckFactMap, sites: Vec<BaselineSite>) -> Vec<BaselineSite> {
    let Some(evidence) = &facts.baseline_sql_gaps else {
        return sites;
    };
    if evidence.native_findings.is_empty() {
        return sites;
    }
    let mut resolved = Vec::with_capacity(sites.len());
    let mut expanded = BTreeSet::new();
    for site in sites {
        let native = site
            .line
            .zip(site.message.as_deref())
            .and_then(|(line, message)| {
                let rule = site.kind.strip_prefix("advisory:")?;
                let key = (rule.into(), site.file.clone(), line, message.into());
                let statements = evidence.native_findings.get(&key)?;
                Some((statements, expanded.insert(key)))
            });
        match native {
            Some((statements, true)) => {
                let message = site.message.as_deref().unwrap_or_default();
                let detail = without_helper_lines(detail(&site.file, site.line, message));
                resolved.extend(statements.values().map(|statement| BaselineSite {
                    fingerprint: fingerprint([statement.as_str(), detail.as_ref()]),
                    ..site.clone()
                }));
            }
            Some((_, false)) => {}
            None => resolved.push(site),
        }
    }
    resolved
}
