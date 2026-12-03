use super::{fingerprint, BaselineSite, RuleFinding, SqlFingerprints};

impl SqlFingerprints {
    pub fn remember_owners<'a>(
        &mut self,
        finding: &RuleFinding,
        statements: impl IntoIterator<Item = String>,
        details: impl IntoIterator<Item = &'a str>,
    ) {
        let details: Vec<_> = details.into_iter().collect();
        self.1
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .extend(
                statements
                    .into_iter()
                    .map(|statement| owner_digest(&statement, &details)),
            );
    }

    pub(super) fn expand_owners(&mut self, sites: Vec<BaselineSite>) -> Vec<BaselineSite> {
        if self.1.is_empty() {
            return sites;
        }
        let mut expanded = Vec::with_capacity(sites.len());
        for site in sites {
            let owners = site
                .line
                .zip(site.message.as_ref())
                .and_then(|(line, message)| {
                    let rule = site.kind.strip_prefix("advisory:")?;
                    self.1
                        .get_mut(&(rule.to_owned(), site.file.clone(), line, message.clone()))
                });
            if let Some(owners) = owners {
                expanded.extend(owners.drain(..).map(|fingerprint| BaselineSite {
                    fingerprint,
                    ..site.clone()
                }));
            } else {
                expanded.push(site);
            }
        }
        expanded
    }
}

fn owner_digest<'a>(statement: &'a str, details: &[&'a str]) -> String {
    fingerprint([fingerprint(
        std::iter::once(statement).chain(details.iter().copied()),
    )])
}
