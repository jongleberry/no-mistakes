use super::{fingerprint, BaselineSite, CheckFactMap};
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
                resolved.extend(statements.values().map(|(current, raw)| BaselineSite {
                    fingerprint: fingerprint([current.as_str()]),
                    legacy_fingerprints: vec![super::legacy::statement_fingerprint(
                        raw, &site.file, site.line, message,
                    )],
                    ..site.clone()
                }));
            }
            Some((_, false)) => {}
            None => resolved.push(site),
        }
    }
    resolved
}
