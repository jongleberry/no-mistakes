use super::status::{PreparedComment, RuleStatus};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
use crate::codebase::ts_source::{HostDirective, SourceStore};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) struct DeferredDuplicateBodyAudit {
    pub(super) path: PathBuf,
    pub(super) file: String,
    pub(super) status: RuleStatus,
}

impl DeferredDuplicateBodyAudit {
    pub(super) fn complete(
        self,
        sources: &SourceStore,
        session: &AnalysisSession,
    ) -> Vec<PreparedComment> {
        let found = sources.duplicate_body_directives(&self.path, Some(session));
        prepared_duplicate_bodies(found.as_deref(), &self.file, self.status)
    }
}

pub(super) fn prepared_duplicate_bodies(
    found: Option<&[HostDirective]>,
    file: &str,
    status: RuleStatus,
) -> Vec<PreparedComment> {
    found
        .into_iter()
        .flatten()
        .filter(|item| *item.rule == *RULE_ID)
        .filter_map(|item| status.prepare(file, item))
        .collect()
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
