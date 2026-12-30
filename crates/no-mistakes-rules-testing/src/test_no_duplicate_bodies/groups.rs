use super::baseline::{Identities, ProjectLocation};
use super::extract::{Segment, TestBody};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::test_no_duplicate_bodies::ReportedTest;
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::sync::Arc;

mod report;

pub use no_mistakes_testing_engine::ids::TEST_NO_DUPLICATE_BODIES as RULE_ID;

thread_local! {
    #[doc(hidden)]
    pub static PREFIX_SEARCHES: Cell<usize> = const { Cell::new(0) };
}

#[derive(Clone)]
pub struct Member<'a> {
    pub file: Arc<str>,
    pub location: Option<Arc<ProjectLocation>>,
    pub body: &'a TestBody,
    pub suppressed: bool,
}

type ExactGroups<'b, 'a> = FxHashMap<(bool, &'a [Segment]), Vec<&'b Member<'a>>>;

struct PendingFinding<'a> {
    kind: &'static str,
    message: Option<&'a str>,
    anchor: Member<'a>,
    group: Vec<Member<'a>>,
}

pub struct Report<'a> {
    pending: Vec<PendingFinding<'a>>,
    exact_groups: Vec<Vec<ReportedTest>>,
    defer_suppression: bool,
    identities: Option<&'a Identities>,
}

impl<'a> Report<'a> {
    pub fn new(defer_suppression: bool, identities: Option<&'a Identities>) -> Self {
        Self {
            pending: Vec::new(),
            exact_groups: Vec::new(),
            defer_suppression,
            identities,
        }
    }

    pub fn collect(&mut self, members: &[Member<'a>], message: Option<&'a str>) {
        let mut exact = ExactGroups::default();
        let mut suites: FxHashMap<(&str, u32), Vec<usize>> = FxHashMap::default();
        let mut classes = FxHashMap::default();
        for (index, member) in members.iter().enumerate() {
            let body = member.body;
            exact
                .entry((body.expression, &body.segments))
                .or_default()
                .push(member);
            for class in &body.collecting_classes {
                classes.entry(class).or_insert_with(Vec::new).push(index);
            }
            if let Some(suite) = body.suite.filter(|_| !body.expression) {
                suites.entry((&member.file, suite)).or_default().push(index);
            }
        }

        for group in exact.into_values().filter(|group| group.len() > 1) {
            self.emit("Identical test bodies", message, group, None);
        }

        for mut suite in suites.into_values().chain(classes.into_values()) {
            if suite.len() > 1 {
                self.emit_prefixes(&mut suite, members, message);
            }
        }
    }

    fn emit_prefixes(
        &mut self,
        suite: &mut [usize],
        members: &[Member<'a>],
        message: Option<&'a str>,
    ) {
        // In lexical order, equal bodies form a run immediately followed by
        // all their strict extensions. Compare actual segments, never hashes.
        let segments = |&index: &usize| members[index].body.segments.as_slice();
        suite.sort_by_key(segments);
        let mut remaining = &suite[..];
        for shorter in suite.chunk_by(|a, b| segments(a) == segments(b)) {
            PREFIX_SEARCHES.with(|count| count.set(count.get() + 1));
            remaining = &remaining[shorter.len()..];
            let prefix = segments(&shorter[0]);
            let count = remaining.partition_point(|member| segments(member).starts_with(prefix));
            if count > 0 {
                // Same-line registrations can tie on title. Restore input order
                // so suppressed pairs keep their original baseline fingerprints.
                let mut longer = remaining[..count].to_vec();
                longer.sort_unstable();
                self.emit(
                    "Strict-prefix test bodies in one describe",
                    message,
                    shorter.iter().map(|&i| &members[i]).collect(),
                    Some(longer.into_iter().map(|i| &members[i]).collect()),
                );
            }
        }
    }

    fn emit<'b>(
        &mut self,
        kind: &'static str,
        message: Option<&'a str>,
        mut shorter: Vec<&'b Member<'a>>,
        longer: Option<Vec<&'b Member<'a>>>,
    ) {
        let strict_prefix = longer.is_some();
        let prefix_len = shorter[0].body.segments.len();
        let shorter_active = shorter.iter().any(|member| !member.suppressed);
        shorter.extend(longer.into_iter().flatten());
        shorter.sort_unstable_by_key(|member| {
            (
                member.file.as_ref(),
                member.body.line,
                member.body.title.as_deref(),
                member.body.column,
            )
        });
        let active: Vec<_> = shorter
            .iter()
            .copied()
            .filter(|member| !member.suppressed)
            .collect();
        if active.len() > 1 && (!strict_prefix || shorter_active) {
            let anchor = active[0];
            let has_longer = active
                .iter()
                .any(|member| member.body.segments.len() != anchor.body.segments.len());
            if !strict_prefix || has_longer {
                if !strict_prefix {
                    let mut group: Vec<ReportedTest> = active
                        .iter()
                        .map(|member| ReportedTest {
                            file: Arc::clone(&member.file),
                            span: member.body.span,
                        })
                        .collect();
                    group.sort_unstable();
                    group.dedup();
                    if group.len() > 1 {
                        self.exact_groups.push(group);
                    }
                }
                self.push(kind, message, anchor, &active);
            }
        }
        // Use the ordinary suppression reporter so audit and JSON output credit
        // disabled registrations that would otherwise have matched.
        if self.defer_suppression {
            let first = shorter[0];
            let is_prefix = |member: &Member<'_>| member.body.segments.len() == prefix_len;
            let other = shorter
                .iter()
                .copied()
                .skip(1)
                .find(|member| !strict_prefix || is_prefix(member) != is_prefix(first))
                .expect("duplicate group has a matching registration");
            for member in shorter.iter().copied().filter(|member| member.suppressed) {
                let counterpart = if std::ptr::eq(member, first)
                    || (strict_prefix && is_prefix(member) == is_prefix(first))
                {
                    other
                } else {
                    first
                };
                self.push(kind, message, member, &[member, counterpart]);
            }
        }
    }
}
