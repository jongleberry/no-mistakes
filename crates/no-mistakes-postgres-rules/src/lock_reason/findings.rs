use super::comment::{reason_message, ReasonStatus};
pub use super::site_identity::SiteIdentity;
use super::Policy;
use super::{finding, RULE_ID};
use no_mistakes_postgres_engine::{SqlStatementFileFacts, UndeclaredExecutorType};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use no_mistakes_postgres_sql::SqlFunctionCallFact;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub const PARSE_GAP: &str = "SQL could not be parsed completely";
pub const ROUTINE_GAP: &str = "stored routine body could not be resolved";
pub const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

type QueryGap = (
    (u32, u32),
    usize,
    no_mistakes_postgres_engine::SqlResidualReason,
    String,
);

#[derive(Default)]
pub struct FileOutcome {
    pub findings: Vec<RuleFinding>,
    pub unmarked: Vec<(SiteIdentity, RuleFinding)>,
    /// Findings of single locks, one for each reading that has one. `settle`
    /// moves them to `findings` and `placed`.
    pub reported: Vec<(SiteIdentity, RuleFinding)>,
    /// Findings of locks in inserted text, with each lock's byte offset and
    /// its place there. Equal findings here are one only when both are equal.
    pub placed: Vec<((usize, usize), RuleFinding)>,
    pub unanalyzable: Vec<RuleFinding>,
    pub query_gaps: Vec<QueryGap>,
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

impl FileOutcome {
    pub(super) fn query_gap(
        &mut self,
        span: (u32, u32),
        reason: no_mistakes_postgres_engine::SqlResidualReason,
        finding: RuleFinding,
    ) {
        self.query_gap_with_input(span, reason, finding, String::new());
    }

    pub(super) fn query_gap_with_input(
        &mut self,
        span: (u32, u32),
        reason: no_mistakes_postgres_engine::SqlResidualReason,
        mut finding: RuleFinding,
        input: String,
    ) {
        finding.message.push_str(&input);
        self.query_gaps
            .push((span, self.unanalyzable.len(), reason, input));
        self.unanalyzable.push(finding);
    }

    pub fn report(&mut self, site: SiteIdentity, finding: RuleFinding) {
        self.reported.push((site, finding));
    }

    /// Keeps one finding for each lock, then splits them. One lock can be in
    /// inserted text in one reading of its query and not in another, so the
    /// readings have to be compared before the split.
    pub fn settle(&mut self) {
        let mut reported = std::mem::take(&mut self.reported);
        reported.sort_by(|(site, finding), (other, earlier)| {
            (finding, site, site.is_placed()).cmp(&(earlier, other, other.is_placed()))
        });
        reported.dedup();
        for (site, finding) in reported {
            if site.is_placed() {
                self.placed.push(((site.column(), site.place()), finding));
            } else {
                self.findings.push(finding);
            }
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
                SqlIsolation::Serializable => self.report(identity, finding(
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
            self.report(identity, finding);
        }
    }

    pub fn append(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.unmarked.extend(other.unmarked);
        self.reported.extend(other.reported);
        self.placed.extend(other.placed);
        let offset = self.unanalyzable.len();
        self.query_gaps.extend(
            other
                .query_gaps
                .into_iter()
                .map(|(span, index, reason, input)| (span, offset + index, reason, input)),
        );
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
