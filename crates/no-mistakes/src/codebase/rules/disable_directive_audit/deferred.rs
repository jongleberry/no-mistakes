use super::status::{DirectiveStatus, PreparedComment, RuleStatus};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
use crate::codebase::ts_source::{disable_directives, project_directive, SourceStore};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) struct DeferredDuplicateBodyAudit {
    pub(super) path: PathBuf,
    pub(super) file: String,
    pub(super) enabled: bool,
}

impl DeferredDuplicateBodyAudit {
    pub(super) fn complete(
        self,
        sources: &SourceStore,
        session: &AnalysisSession,
    ) -> Vec<PreparedComment> {
        let status = if self.enabled {
            DirectiveStatus::Enabled
        } else {
            DirectiveStatus::Disabled
        };
        sources
            .duplicate_body_directive_source(&self.path, Some(session))
            .into_iter()
            .flat_map(|source| {
                prepared_duplicate_bodies(&source, &self.file, RuleStatus::effective(status))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

pub(super) fn prepared_duplicate_bodies<'a>(
    projected: &'a str,
    file: &'a str,
    status: RuleStatus,
) -> impl Iterator<Item = PreparedComment> + 'a {
    disable_directives(projected, true)
        .into_iter()
        .filter(|named| named.rule == RULE_ID)
        .filter_map(move |named| {
            Some(PreparedComment {
                file: file.to_owned(),
                rule: named.rule,
                directive: project_directive(named.directive),
                status: status.effective_status()?,
            })
        })
}

/// A file whose comments come from the shared parse, which runs after the audit is
/// prepared. Only the rules that the audit would report are kept.
pub(super) struct DeferredJavascriptAudit {
    pub(super) path: PathBuf,
    pub(super) file: String,
    pub(super) statuses: BTreeMap<String, RuleStatus>,
}

impl DeferredJavascriptAudit {
    pub(super) fn complete(
        &self,
        sources: &SourceStore,
        session: Option<&AnalysisSession>,
    ) -> Vec<PreparedComment> {
        let Some(comments) = sources.suppressions_for_path(&self.path) else {
            return Vec::new();
        };
        comments
            .audit_directives(session)
            .iter()
            .filter_map(|item| self.statuses.get(&*item.rule)?.prepare(&self.file, item))
            .collect()
    }
}
