use super::comment::{reason_message, ReasonStatus};
use super::Policy;
use super::{finding, RULE_ID};
use no_mistakes_postgres_engine::{SqlStatementFileFacts, UndeclaredExecutorType};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use no_mistakes_postgres_sql::SqlFunctionCallFact;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

pub const PARSE_GAP: &str = "SQL could not be parsed completely";
pub const ROUTINE_GAP: &str = "stored routine body could not be resolved";
pub const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

#[derive(Default)]
pub struct FileOutcome {
    pub findings: Vec<RuleFinding>,
    pub unmarked: Vec<(SiteIdentity, RuleFinding)>,
    /// Findings from a later line of inserted text, with that line's row. It
    /// shares a source line with the other rows, so equal findings here are
    /// only the same finding when the row is equal too.
    pub placed: Vec<(usize, RuleFinding)>,
    pub unanalyzable: Vec<RuleFinding>,
    pub rule_local_gaps: Vec<RuleFinding>,
}

pub fn is_lock_category(category: &str) -> bool {
    !matches!(category, "nowait" | "skip-locked")
}

pub fn matches_sql_helper(options: &Policy, call: &SqlFunctionCallFact) -> bool {
    let Some(terminal) = call.name_parts.last() else {
        return false;
    };
    let name = call.name_parts.join(".");
    options.helpers.matches_sql(&name, terminal)
}

pub fn statement_has_lock_work(options: &Policy, statement: &SqlStatementFileFacts) -> bool {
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
pub struct SiteIdentity {
    call_start: u32,
    source_file: Option<PathBuf>,
    row: usize,
    column: usize,
    inserted_row: usize,
}

impl SiteIdentity {
    pub fn local(row: usize, column: usize) -> Self {
        Self::mapped(None, row, column, None, 0)
    }

    pub fn mapped(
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
            inserted_row: 0,
        }
    }

    /// Tells two places in one inserted text apart. A site known by its byte
    /// offset keeps that identity alone.
    pub fn inserted(mut self, row: usize) -> Self {
        if self.row != 0 {
            self.inserted_row = row;
        }
        self
    }

    pub fn use_report_file(&mut self, resolve: impl FnOnce() -> PathBuf) {
        self.source_file.get_or_insert_with(resolve);
    }
}

impl FileOutcome {
    pub fn report(&mut self, site: &SiteIdentity, finding: RuleFinding) {
        match site.inserted_row {
            0 => self.findings.push(finding),
            row => self.placed.push((row, finding)),
        }
    }

    pub fn push_reason(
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
                SqlIsolation::Serializable => self.report(&identity, finding(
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
            self.report(&identity, finding);
        }
    }

    pub fn append(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.unmarked.extend(other.unmarked);
        self.placed.extend(other.placed);
        self.unanalyzable.extend(other.unanalyzable);
        self.rule_local_gaps.extend(other.rule_local_gaps);
    }
}

pub fn unanalyzable_finding(rel: &str, line: usize, reason: &str) -> RuleFinding {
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

pub fn push_undeclared_executors(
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
