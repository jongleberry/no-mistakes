use super::baseline::{Identities, ProjectLocation};
use super::extract::{Segment, TestBody};
use crate::fx::FxHashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::sync::Arc;

mod report;

pub(super) struct Member<'a> {
    pub(super) file: Arc<str>,
    pub(super) location: Option<Arc<ProjectLocation>>,
    pub(super) body: &'a TestBody,
    pub(super) suppressed: bool,
}

type ExactGroups<'a> = FxHashMap<(bool, &'a [Segment]), Vec<&'a Member<'a>>>;

pub(super) fn findings(
    members: &[Member<'_>],
    message: Option<&str>,
    defer_suppression: bool,
    identities: Option<&Identities>,
) -> Vec<RuleFinding> {
    let mut output = Report {
        findings: Vec::new(),
        message,
        defer_suppression,
        identities,
    };
    let mut exact = ExactGroups::default();
    let mut suites: FxHashMap<(&str, u32), Vec<&Member<'_>>> = FxHashMap::default();
    for member in members {
        let body = member.body;
        exact
            .entry((body.expression, &body.segments))
            .or_default()
            .push(member);
        if let Some(suite) = body.suite.filter(|_| !body.expression) {
            suites
                .entry((&member.file, suite))
                .or_default()
                .push(member);
        }
    }

    for group in exact.into_values().filter(|group| group.len() > 1) {
        output.emit("Identical test bodies", group, None);
    }

    for mut suite in suites.into_values() {
        if suite.len() > 1 {
            output.emit_prefixes(&mut suite);
        }
    }
    output.findings
}

struct Report<'a> {
    findings: Vec<RuleFinding>,
    message: Option<&'a str>,
    defer_suppression: bool,
    identities: Option<&'a Identities>,
}

impl Report<'_> {
    fn emit_prefixes(&mut self, suite: &mut [&Member<'_>]) {
        // In lexical order, equal bodies form a run immediately followed by
        // all their strict extensions. Compare actual segments, never hashes.
        suite.sort_unstable_by_key(|member| member.body.segments.as_slice());
        let mut remaining = &suite[..];
        for shorter in suite.chunk_by(|a, b| a.body.segments == b.body.segments) {
            #[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
            super::tests::PREFIX_SEARCHES.with(|count| count.set(count.get() + 1));
            remaining = &remaining[shorter.len()..];
            let prefix = &shorter[0].body.segments;
            let count =
                remaining.partition_point(|member| member.body.segments.starts_with(prefix));
            if count > 0 {
                self.emit(
                    "Strict-prefix test bodies in one describe",
                    shorter.to_vec(),
                    Some(remaining[..count].to_vec()),
                );
            }
        }
    }

    fn emit<'a>(
        &mut self,
        kind: &str,
        mut shorter: Vec<&'a Member<'a>>,
        longer: Option<Vec<&'a Member<'a>>>,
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
                self.push(kind, anchor, &active);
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
                self.push(kind, member, &[member, counterpart]);
            }
        }
    }
}
