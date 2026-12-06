use super::comment::{reason_message, ReasonStatus};
use super::comments_index::CommentIndex;
use super::options::CompiledOptions;
use super::{finding, RULE_ID};
use crate::codebase::postgres::check_analysis::file::LockReasonSyntax;
use crate::codebase::postgres::{
    SqlFunctionCallFact, SqlStatementFileFacts, UndeclaredExecutorType,
};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use std::path::{Path, PathBuf};

pub(super) const PARSE_GAP: &str = "SQL could not be parsed completely";
pub(super) const ROUTINE_GAP: &str = "stored routine body could not be resolved";
pub(super) const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

#[derive(Default)]
pub(super) struct FileOutcome {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) unmarked: Vec<(SiteIdentity, RuleFinding)>,
    pub(super) unanalyzable: Vec<RuleFinding>,
    pub(super) rule_local_gaps: Vec<RuleFinding>,
}

pub(super) struct TsComments<'a> {
    pub(super) path: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) syntax: Option<&'a LockReasonSyntax>,
    pub(super) marker: &'a str,
    pub(super) spans: &'a [(u32, u32)],
    pub(super) index: Option<CommentIndex>,
}

impl TsComments<'_> {
    pub(super) fn get(&mut self) -> Option<&CommentIndex> {
        if self.index.is_none() {
            let syntax = self.syntax?;
            let source = self.sources.read_source_path(self.path).ok()?;
            self.index =
                Some(CommentIndex::for_ts(&source, syntax, self.spans).with_marker(self.marker));
        }
        self.index.as_ref()
    }
}

pub(super) fn is_lock_category(category: &str) -> bool {
    !matches!(category, "nowait" | "skip-locked")
}

pub(super) fn matches_sql_helper(options: &CompiledOptions, call: &SqlFunctionCallFact) -> bool {
    let Some(terminal) = call.name_parts.last() else {
        return false;
    };
    let name = call.name_parts.join(".");
    options.matches_sql_helper(&name, terminal)
}

pub(super) fn statement_has_lock_work(
    options: &CompiledOptions,
    statement: &SqlStatementFileFacts,
) -> bool {
    statement
        .lock_inventory
        .iter()
        .any(|lock| is_lock_category(&lock.category))
        || statement
            .function_calls
            .iter()
            .any(|call| matches_sql_helper(options, call))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SiteIdentity {
    call_start: u32,
    source_file: Option<PathBuf>,
    row: usize,
    column: usize,
}

impl SiteIdentity {
    pub(super) fn local(row: usize, column: usize) -> Self {
        Self::mapped(None, row, column, None, 0)
    }

    pub(super) fn mapped(
        source_file: Option<PathBuf>,
        row: usize,
        column: usize,
        offset: Option<usize>,
        fallback_call: u32,
    ) -> Self {
        let call_start = if source_file.is_some() || offset.is_some() {
            0
        } else {
            fallback_call
        };
        let (row, column) = offset.map_or((row, column), |offset| (0, offset));
        Self {
            call_start,
            source_file,
            row,
            column,
        }
    }

    pub(super) fn use_report_file(&mut self, root: &Path, report_file: &str) {
        self.source_file
            .get_or_insert_with(|| root.join(report_file));
    }
}

impl FileOutcome {
    pub(super) fn push_reason(
        &mut self,
        rel: &str,
        site: (usize, SiteIdentity),
        category: &str,
        status: ReasonStatus,
        marker: &str,
        isolation: SqlIsolation,
    ) {
        if status == ReasonStatus::Valid {
            return;
        }
        let (line, identity) = site;
        if status == ReasonStatus::Ux {
            match isolation {
                SqlIsolation::Serializable => self.findings.push(finding(
                    rel.to_owned(),
                    line,
                    format!("{rel}:{line}: PostgreSQL {category} lock with `category: ux` runs in a SERIALIZABLE transaction. Use READ COMMITTED with lock_timeout to avoid serialization failures after waiting."),
                    category.to_owned(),
                )),
                SqlIsolation::Unknown => self.rule_local_gaps.push(unanalyzable_finding(
                    rel, line, "transaction isolation for the UX lock is unknown",
                )),
                SqlIsolation::Other => {}
            }
            return;
        }
        let line = line.max(1);
        let finding = finding(
            rel.to_owned(),
            line,
            reason_message(rel, line, category, status, marker),
            category.to_owned(),
        );
        if status == ReasonStatus::Absent {
            self.unmarked.push((identity, finding));
        } else {
            self.findings.push(finding);
        }
    }

    pub(super) fn append(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.unmarked.extend(other.unmarked);
        self.unanalyzable.extend(other.unanalyzable);
        self.rule_local_gaps.extend(other.rule_local_gaps);
    }
}

pub(super) fn unanalyzable_finding(rel: &str, line: usize, reason: &str) -> RuleFinding {
    let line = line.max(1);
    finding(
        rel.to_owned(),
        line,
        format!(
            "{rel}:{line}: cannot verify {RULE_ID} ({reason}). Make the configured SQL or helper call statically analyzable, suppress with `no-mistakes-disable-next-line {RULE_ID}: reason`, or set options.unanalyzable to advise or ignore"
        ),
        "unanalyzable".into(),
    )
}

pub(super) fn push_undeclared_executors(
    rel: &str,
    undeclared: &[UndeclaredExecutorType],
    out: &mut Vec<RuleFinding>,
) {
    for item in undeclared {
        let reason = if item.configured_type {
            format!(
                "configured executor receiver `{}` cannot be statically resolved",
                item.receiver_name
            )
        } else if item.known_type {
            format!(
                "undeclared executor type `{}` from `{}`",
                item.type_name, item.module
            )
        } else {
            format!(
                "receiver `{}` has no declared executor type",
                item.receiver_name
            )
        };
        out.push(unanalyzable_finding(rel, item.line as usize, &reason));
    }
}
