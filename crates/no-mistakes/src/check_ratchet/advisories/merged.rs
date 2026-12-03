use super::{BaselineSite, CheckFactMap};

pub(super) fn expand(facts: &CheckFactMap, sites: Vec<BaselineSite>) -> Vec<BaselineSite> {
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
        let count = owners.map_or(1, |owners| owners.len());
        expanded.extend(std::iter::repeat_n(site, count));
    }
    expanded
}
