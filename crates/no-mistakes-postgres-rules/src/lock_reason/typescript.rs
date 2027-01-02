use super::comment::ReasonStatus;
use super::comments_index::TsComments;
use super::findings::{FileOutcome, SiteIdentity};
use super::{embedded, Policy};
use no_mistakes_postgres_engine::{
    lock_reason::LockReasonSyntax, EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::Path;

pub struct TypeScriptFile<'a> {
    pub path: &'a Path,
    pub fragments: &'a super::FragmentReasons,
    pub sources: &'a dyn RuleSources,
    pub syntax: Option<&'a LockReasonSyntax>,
    pub spans: &'a [(u32, u32)],
    pub embedded: Option<(&'a EmbeddedSqlFileFacts, &'a [SqlStatementFileFacts])>,
    pub followed: Option<embedded::HandOffs<'a>>,
}

impl TypeScriptFile<'_> {
    pub fn check<'a>(
        self,
        options: &Policy,
        rel: &str,
        calls: impl Iterator<Item = (&'a str, usize, u32)>,
        record_gap: impl FnMut((u32, u32), &EmbeddedSqlCall),
    ) -> FileOutcome {
        let mut out = FileOutcome::default();
        let mut comments = TsComments {
            path: self.path,
            fragments: self.fragments,
            sources: self.sources,
            syntax: self.syntax,
            marker: options.marker,
            spans: self.spans,
            locks: Default::default(),
            index: None,
        };
        // Register all helper sites before embedded locks can trigger comment indexing.
        let mut helpers = Vec::new();
        if !options.helpers.is_empty() {
            for (callee, line, offset) in calls {
                let terminal = callee.rsplit('.').next().unwrap_or(callee);
                if options.helpers.matches(callee, terminal) {
                    comments.locks.calls.push(offset);
                    helpers.push((line, offset));
                }
            }
        }
        if let Some((file, statements)) = self.embedded {
            let facts = embedded::FileFacts {
                embedded: file,
                statements,
                followed: self.followed,
            };
            embedded::collect(options, rel, facts, &mut comments, &mut out, record_gap);
        }
        for (line, offset) in helpers {
            let status = comments.get().map_or(ReasonStatus::Absent, |index| {
                index.status_for_ts_offset(line, offset)
            });
            out.push_reason(
                rel,
                (line, SiteIdentity::local(0, offset as usize)),
                "helper",
                status,
                options.marker,
                SqlIsolation::Unknown,
            );
        }
        out
    }

    pub fn check_calls(
        self,
        options: &Policy,
        rel: &str,
        calls: &[EmbeddedSqlCall],
        call_spans: &[(u32, u32)],
        statements: &[SqlStatementFileFacts],
        only_span: Option<(u32, u32)>,
    ) -> FileOutcome {
        let mut out = FileOutcome::default();
        let mut comments = TsComments {
            path: self.path,
            fragments: self.fragments,
            sources: self.sources,
            syntax: self.syntax,
            marker: options.marker,
            spans: self.spans,
            locks: Default::default(),
            index: None,
        };
        let list = embedded::CallList {
            calls,
            call_spans,
            statements,
            followed: None,
            only_span,
        };
        embedded::check_call_list(options, rel, list, &mut comments, &mut out, |_, _| {});
        out
    }
}
