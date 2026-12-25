use super::{
    detail, fingerprint, legacy, relative_slash_path, resolve, BaselineSite, CheckFactMap,
    RuleFinding, SqlDigest, SqlFingerprints, VecDeque,
};
use crate::check_ratchet::SQL_ADVISORY_OWNER_PROFILE;
use std::path::{Path, PathBuf};

impl SqlFingerprints {
    pub(super) fn take(
        &mut self,
        root: &Path,
        facts: &CheckFactMap,
        (rule, file, line, message): (&str, &str, usize, &str),
        (target, import): (Option<&str>, Option<&str>),
        span: Option<(u32, u32)>,
        legacy_message: Option<&str>,
    ) -> Option<SqlDigest> {
        if !rule.starts_with("postgres-") {
            return None;
        }
        let key = (rule.into(), file.into(), line, message.into());
        if let Some(digest) = self.0.get_mut(&key).and_then(VecDeque::pop_front).flatten() {
            return Some(digest);
        }
        let locate = crate::codebase::postgres_analysis::hooks().ratchet_sql_line_digest;
        let statement = locate(&resolve(root, Path::new(file)), facts, line, span)?;
        let target = detail::normalized_target(rule, target, import);
        let import = import.unwrap_or("");
        let current = if target.is_empty() && import.is_empty() {
            fingerprint([statement.as_str()])
        } else {
            fingerprint([statement.as_str(), target.as_ref(), import])
        };
        if rule == "postgres-table-shape"
            && target.is_empty()
            && (import.starts_with("view:") || import.starts_with("materialized-view:"))
        {
            self.3.record(file, &statement, &current);
        }
        let mut legacy = vec![legacy::statement_fingerprint(
            &statement,
            file,
            Some(line),
            message,
        )];
        if let Some(old) = legacy_message {
            let old_fp = legacy::statement_fingerprint(&statement, file, Some(line), old);
            if !legacy.contains(&old_fp) {
                legacy.push(old_fp);
            }
        }
        Some((current, legacy))
    }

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

    pub fn owner_digest<'a>(statement: &'a str, details: &[&'a str]) -> String {
        owner_digest(statement, details)
    }

    pub fn remember_owners<'a>(
        &mut self,
        root: &Path,
        finding: &RuleFinding,
        owners: impl IntoIterator<Item = (PathBuf, String, Option<Vec<String>>)>,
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
            .extend(owners.into_iter().map(|(path, statement, legacy)| {
                let file = relative_slash_path(root, &path);
                let owner = (file != finding.file).then_some(file);
                (owner, owner_digest(&statement, &details), legacy)
            }));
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
                        Some(fps) => fps,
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
