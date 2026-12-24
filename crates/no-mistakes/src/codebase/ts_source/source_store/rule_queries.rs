use super::SourceDisableComments;
use crate::codebase::analysis_session::AnalysisSession;
use std::collections::BTreeSet;

/// For rules whose findings depend on a suppression, so they cannot leave it to the
/// shared filter that runs after them.
impl SourceDisableComments {
    /// Those of `lines` where a comment suppresses `rule`. `session` holds the comments
    /// of the shared parse.
    pub(crate) fn disabled_lines(
        &self,
        rule: &str,
        lines: impl IntoIterator<Item = u32>,
        session: &AnalysisSession,
    ) -> BTreeSet<u32> {
        if !self.names_rule(rule) {
            return BTreeSet::new();
        }
        self.host_directives(Some(session));
        lines
            .into_iter()
            .filter(|line| self.matching(rule, Some(*line), true).is_some())
            .collect()
    }

    /// Whether a comment suppresses `rule` anywhere in this file.
    pub(crate) fn disables(&self, rule: &str) -> bool {
        if !self.names_rule(rule) {
            return false;
        }
        let audited;
        let found = match self.host_directives(None) {
            Some(found) => &found[..],
            None => {
                audited = self.audit_directives(None);
                &audited[..]
            }
        };
        found
            .iter()
            .any(|item| item.misplaced.is_none() && *item.rule == *rule)
    }
}
