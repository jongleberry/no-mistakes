use super::SourceDisableComments;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{
    host_directives, host_role, listed_rules, matching_host_directive, named_rule, text_directives,
    DisableDirective, HostDirective, HostRole,
};
use no_mistakes_rule_kernel::suppression::{SuppressionDirective, SuppressionDirectiveKind};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

const PREFIX: &str = "no-mistakes-disable-";

#[derive(Default)]
pub(super) struct HostSlots {
    directives: OnceLock<Option<Arc<[HostDirective]>>>,
    beyond_leading: OnceLock<bool>,
}

const LINE_BREAKS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

/// Reads the text after a directive keyword without knowing whether it is a comment.
fn raw_part(text: &str) -> Option<&str> {
    let line = text.split(LINE_BREAKS).next()?;
    let line = line.split("*/").next().unwrap_or(line);
    let line = line.split("-->").next().unwrap_or(line);
    let (_, rest) = line.split_once(' ')?;
    Some(rest.trim())
}

impl SourceDisableComments {
    /// Directives in the real comments of this file. `None` means that no grammar
    /// covers it, or that it does not parse, and the line scanner decides.
    pub(crate) fn host_directives(
        &self,
        session: Option<&AnalysisSession>,
    ) -> Option<&Arc<[HostDirective]>> {
        self.host
            .directives
            .get_or_init(|| {
                if !self.source.contains(PREFIX) {
                    return Some(Arc::from([]));
                }
                if !no_mistakes_ts_facts::extract::is_indexable(&self.path) {
                    return host_directives(&self.source, &self.path).map(Into::into);
                }
                let fallback;
                let session = if let Some(session) = session {
                    session
                } else {
                    fallback = AnalysisSession::new(self.observer.clone());
                    &fallback
                };
                session.javascript_directives(&self.path, &self.source)
            })
            .as_ref()
    }

    pub(super) fn adopt_host_directives(
        &self,
        source: &Arc<str>,
        found: &Option<Arc<[HostDirective]>>,
    ) {
        if Arc::ptr_eq(source, &self.source) || *source == self.source {
            self.host.directives.get_or_init(|| found.clone());
        }
    }

    /// Whether the first name of some directive could name `rule`. Saves a parse when none can.
    pub(crate) fn names_rule(&self, rule: &str) -> bool {
        self.source
            .match_indices(PREFIX)
            .filter_map(|(at, _)| raw_part(&self.source[at..]))
            .any(|part| named_rule(part) == rule)
    }

    /// Every rule that a directive in this file could name, comment or not.
    pub(crate) fn possible_rules(&self) -> BTreeSet<&str> {
        self.source
            .match_indices(PREFIX)
            .filter_map(|(at, _)| raw_part(&self.source[at..]))
            .flat_map(|part| std::iter::once(named_rule(part)).chain(listed_rules(part)))
            .filter(|rule| !rule.is_empty())
            .collect()
    }

    /// The directives that the audit and whole-file consumers judge.
    pub(crate) fn audit_directives(&self, session: Option<&AnalysisSession>) -> Vec<HostDirective> {
        match self.host_directives(session) {
            Some(found) => found.iter().filter(|item| item.audited).cloned().collect(),
            None => {
                let start = self.source.len() - self.source.trim_start_matches('\u{FEFF}').len();
                text_directives(&self.source, start..self.source.len(), 1, true).collect()
            }
        }
    }

    pub(super) fn host_matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        let authority = host_role(&self.path);
        if !matches!(authority, Some(HostRole::Decides | HostRole::Adds)) || !self.beyond_leading()
        {
            return self.physical.matching(rule, line, track_quotes);
        }
        let scanned = if authority == Some(HostRole::Decides) {
            self.physical.matching_leading(rule, line)
        } else {
            self.physical.matching(rule, line, track_quotes)
        };
        if scanned.is_some() {
            return scanned;
        }
        match self.host_directives(None) {
            Some(found) => matching_host_directive(found, rule, line?).map(|item| item.directive),
            None => self.physical.matching(rule, line, track_quotes),
        }
    }

    /// The leading scan already finds every file and next-line directive, except one
    /// in a block comment, so most files with directives need no parse here.
    fn beyond_leading(&self) -> bool {
        *self.host.beyond_leading.get_or_init(|| {
            self.source.match_indices(PREFIX).any(|(at, _)| {
                self.source[at + PREFIX.len()..].starts_with("line ")
                    || self.source[..at].trim_end().ends_with("/*")
            })
        })
    }

    pub(super) fn host_directive_reason(
        &self,
        rule: &str,
        directive: &SuppressionDirective,
        track_quotes: bool,
    ) -> Option<String> {
        let line = u32::try_from(directive.line).ok()?;
        let wanted = match directive.kind {
            SuppressionDirectiveKind::File => DisableDirective::File { line },
            SuppressionDirectiveKind::Line => DisableDirective::Line { line },
            SuppressionDirectiveKind::NextLine => DisableDirective::NextLine { line },
        };
        let decides = host_role(&self.path) != Some(HostRole::AuditOnly);
        let known = decides
            .then(|| self.host_directives(None))
            .flatten()
            .and_then(|found| {
                found.iter().find(|item| {
                    item.misplaced.is_none() && *item.rule == *rule && item.directive == wanted
                })
            });
        match known {
            Some(item) => item.reason.as_deref().map(str::to_owned),
            None => self
                .physical
                .directive_reason(rule, directive, track_quotes),
        }
    }
}
