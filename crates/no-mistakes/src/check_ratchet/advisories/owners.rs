use super::{
    fingerprint, relative_slash_path, BaselineSite, RuleFinding, SqlDigest, SqlFingerprints,
};
use crate::check_ratchet::SQL_ADVISORY_OWNER_PROFILE;
use std::path::{Path, PathBuf};

impl SqlFingerprints {
    pub fn remember(
        &mut self,
        finding: &RuleFinding,
        parts: Option<impl IntoIterator<Item = impl AsRef<str>>>,
        legacy_parts: Option<impl IntoIterator<Item = impl AsRef<str>>>,
    ) {
        let legacy = legacy_parts
            .map(|parts| fingerprint([fingerprint(parts)]))
            .into_iter()
            .collect();
        self.remember_digest(
            finding,
            parts.map(|parts| (fingerprint([fingerprint(parts)]), legacy)),
        );
    }

    pub(super) fn remember_digest(&mut self, finding: &RuleFinding, digest: Option<SqlDigest>) {
        self.0
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .push_back(digest);
    }

    #[doc(hidden)]
    pub fn remember_metadata<'a>(&mut self, findings: impl IntoIterator<Item = &'a RuleFinding>) {
        for finding in findings {
            if finding.target.is_none() && finding.import.is_none() {
                continue;
            }
            self.2
                .entry((
                    finding.rule.clone(),
                    finding.file.clone(),
                    finding.line,
                    finding.message.clone(),
                ))
                .or_default()
                .push_back((finding.target.clone(), finding.import.clone()));
        }
    }

    pub(super) fn take_metadata(
        &mut self,
        rule: &str,
        file: &str,
        line: usize,
        message: &str,
    ) -> (Option<String>, Option<String>) {
        self.2
            .get_mut(&(rule.into(), file.into(), line, message.into()))
            .and_then(std::collections::VecDeque::pop_front)
            .unwrap_or((None, None))
    }

    pub fn remember_owners<'a>(
        &mut self,
        root: &Path,
        finding: &RuleFinding,
        owners: impl IntoIterator<Item = (PathBuf, String, Option<String>)>,
        details: impl IntoIterator<Item = &'a str>,
        legacy_details: impl IntoIterator<Item = &'a str>,
    ) {
        let details: Vec<_> = details.into_iter().collect();
        let legacy_details: Vec<_> = legacy_details.into_iter().collect();
        self.1
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .extend(
                owners
                    .into_iter()
                    .map(|(path, statement, legacy_statement)| {
                        let file = relative_slash_path(root, &path);
                        let owner = (file != finding.file).then_some(file);
                        let legacy = legacy_statement
                            .map(|statement| owner_digest(&statement, &legacy_details));
                        (owner, owner_digest(&statement, &details), legacy)
                    }),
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
                expanded.extend(owners.drain(..).map(|(owner, fingerprint, legacy)| {
                    let legacy_fingerprints = match legacy {
                        Some(fp) => vec![fp],
                        None => site.legacy_fingerprints.clone(),
                    };
                    let mut attributed = BaselineSite {
                        fingerprint,
                        legacy_fingerprints,
                        ..site.clone()
                    };
                    if let Some(file) = owner {
                        attributed
                            .analysis_profiles
                            .insert(format!("{SQL_ADVISORY_OWNER_PROFILE}{file}"));
                    }
                    attributed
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
