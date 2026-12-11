use super::scan::{project, DirectiveStatus, PreparedComment};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
use crate::codebase::ts_source::{disable_directives, SourceStore};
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
        let Some(source) = sources.duplicate_body_directive_source(&self.path, Some(session))
        else {
            return Vec::new();
        };
        disable_directives(source.as_ref(), true)
            .into_iter()
            .filter(|named| named.rule == RULE_ID)
            .map(|named| PreparedComment {
                file: self.file.clone(),
                rule: named.rule,
                directive: project(named.directive),
                status: if self.enabled {
                    DirectiveStatus::Enabled
                } else {
                    DirectiveStatus::Disabled
                },
            })
            .collect()
    }
}
