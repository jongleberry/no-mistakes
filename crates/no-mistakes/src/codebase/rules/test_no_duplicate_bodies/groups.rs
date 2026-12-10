use super::extract::{Segment, TestBody};
use super::RULE_ID;
use crate::fx::FxHashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHasher;
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

pub(super) struct Member<'a> {
    pub(super) file: Arc<str>,
    pub(super) location: Option<Arc<str>>,
    pub(super) body: &'a TestBody,
    pub(super) suppressed: bool,
}

type ExactGroups<'a> = FxHashMap<(bool, &'a [Segment]), Vec<&'a Member<'a>>>;
type PrefixGroups<'a> = FxHashMap<(&'a str, u32, u64), Vec<&'a Member<'a>>>;
type PrefixMatches<'a> = FxHashMap<(&'a str, u32, &'a [Segment]), Vec<&'a Member<'a>>>;

pub(super) fn findings(
    members: &[Member<'_>],
    message: Option<&str>,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let mut output = Report {
        findings: Vec::new(),
        message,
        defer_suppression,
    };
    let mut exact = ExactGroups::default();
    let mut suite_members = Vec::new();
    let mut prefix_groups = PrefixGroups::default();
    for member in members {
        let body = member.body;
        exact
            .entry((body.expression, &body.segments))
            .or_default()
            .push(member);
        if let Some(suite) = body.suite.filter(|_| !body.expression) {
            let mut hash = FxHasher::default();
            for part in &body.segments {
                part.hash(&mut hash);
            }
            prefix_groups
                .entry((&member.file, suite, prefix_hash(&hash, body.segments.len())))
                .or_default()
                .push(member);
            suite_members.push((member, suite));
        }
    }

    for group in exact.into_values().filter(|group| group.len() > 1) {
        output.emit("Identical test bodies", group, None);
    }

    let mut prefix_matches = PrefixMatches::default();
    for (member, suite) in suite_members {
        let parts = &member.body.segments;
        // Match whole leading statements without rehashing earlier statements.
        let mut hash = FxHasher::default();
        for (index, part) in parts[..parts.len() - 1].iter().enumerate() {
            part.hash(&mut hash);
            let prefix = &parts[..index + 1];
            let Some(shorter) =
                prefix_groups.get(&(&member.file, suite, prefix_hash(&hash, prefix.len())))
            else {
                continue;
            };
            if shorter
                .iter()
                .any(|shorter| shorter.body.segments == prefix)
            {
                prefix_matches
                    .entry((&member.file, suite, prefix))
                    .or_default()
                    .push(member);
            }
        }
    }
    for ((file, suite, prefix), longer) in prefix_matches {
        let mut hash = FxHasher::default();
        for part in prefix {
            part.hash(&mut hash);
        }
        let shorter = prefix_groups[&(file, suite, prefix_hash(&hash, prefix.len()))]
            .iter()
            .copied()
            .filter(|member| member.body.segments == prefix)
            .collect::<Vec<_>>();
        output.emit(
            "Strict-prefix test bodies in one describe",
            shorter,
            Some(longer),
        );
    }
    output.findings
}

fn prefix_hash(hash: &FxHasher, length: usize) -> u64 {
    let mut hash = hash.clone();
    length.hash(&mut hash);
    hash.finish()
}

struct Report<'a> {
    findings: Vec<RuleFinding>,
    message: Option<&'a str>,
    defer_suppression: bool,
}

impl Report<'_> {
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

    fn push(&mut self, kind: &str, anchor: &Member<'_>, group: &[&Member<'_>]) {
        let locations = group
            .iter()
            .map(|member| {
                let file = member.location.as_deref().unwrap_or(&member.file);
                let location = format!("{file}:{}", member.body.line);
                match &member.body.title {
                    Some(title) => format!("{title:?} at {location}"),
                    None => location,
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let guidance = self
            .message
            .unwrap_or("Merge these cases into one test or make each assert something different.");
        self.findings.push(RuleFinding {
            rule: RULE_ID.into(),
            file: anchor.file.to_string(),
            line: anchor.body.line,
            message: format!("{kind}: {locations}. {guidance}"),
            import: None,
            target: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
}
