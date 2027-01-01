use super::{Member, PendingFinding, Report, RuleFinding};
use crate::test_no_duplicate_bodies::{baseline, RULE_ID};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) const DEFAULT_GUIDANCE: &str =
    "Merge these cases into one test or make each assert something different.";

type MemberKey<'a> = (
    &'a str,
    Option<(&'a str, &'a str)>,
    usize,
    usize,
    Option<&'a str>,
);
type FindingDedupKey<'a> = (
    &'static str,
    Option<&'a str>,
    MemberKey<'a>,
    Vec<MemberKey<'a>>,
);

impl<'a> Report<'a> {
    pub(super) fn push(
        &mut self,
        kind: &'static str,
        message: Option<&'a str>,
        anchor: &Member<'a>,
        group: &[&Member<'a>],
    ) {
        self.pending.push(PendingFinding {
            kind,
            message,
            anchor: anchor.clone(),
            group: group.iter().map(|member| (*member).clone()).collect(),
        });
    }

    pub fn finish(self) -> Vec<RuleFinding> {
        self.finish_with_exact_groups().0
    }

    pub fn finish_with_exact_groups(
        self,
    ) -> (
        Vec<RuleFinding>,
        Vec<Vec<no_mistakes_testing_engine::test_no_duplicate_bodies::ReportedTest>>,
    ) {
        let mut exact_groups = self.exact_groups;
        exact_groups.sort_unstable();
        exact_groups.dedup();
        let mut seen: FxHashSet<FindingDedupKey<'_>> = FxHashSet::default();
        let unique: Vec<&PendingFinding<'_>> = self
            .pending
            .iter()
            .filter(|entry| seen.insert(dedup_key(entry)))
            .collect();
        let rendered: Vec<_> = unique
            .iter()
            .map(|entry| format_message(entry.kind, &entry.group, entry.message, false))
            .collect();
        let mut counts: FxHashMap<(&str, usize, &str), usize> = FxHashMap::default();
        for (entry, message) in unique.iter().zip(&rendered) {
            *counts
                .entry((entry.anchor.file.as_ref(), entry.anchor.body.line, message))
                .or_default() += 1;
        }
        let mut findings = Vec::with_capacity(unique.len());
        for (entry, default_message) in unique.iter().zip(&rendered) {
            let collides = counts
                .get(&(
                    entry.anchor.file.as_ref(),
                    entry.anchor.body.line,
                    default_message,
                ))
                .is_some_and(|count| *count > 1);
            let message = if collides {
                format_message(entry.kind, &entry.group, entry.message, true)
            } else {
                default_message.clone()
            };
            let finding = RuleFinding {
                rule: RULE_ID.into(),
                file: entry.anchor.file.to_string(),
                line: entry.anchor.body.line,
                message,
                import: None,
                target: None,
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            };
            if let Some(identities) = self.identities {
                baseline::remember(
                    identities,
                    &finding,
                    entry.kind,
                    &entry.anchor,
                    &entry.group,
                );
            }
            findings.push(finding);
        }
        (findings, exact_groups)
    }
}

fn member_key<'a>(member: &'a Member<'a>) -> MemberKey<'a> {
    (
        member.file.as_ref(),
        member
            .location
            .as_ref()
            .map(|project| (project.display.as_str(), project.key.as_str())),
        member.body.line,
        member.body.column,
        member.body.title.as_deref(),
    )
}

fn dedup_key<'a>(entry: &'a PendingFinding<'a>) -> FindingDedupKey<'a> {
    (
        entry.kind,
        entry.message,
        member_key(&entry.anchor),
        entry.group.iter().map(member_key).collect(),
    )
}

fn format_message(
    kind: &str,
    group: &[Member<'_>],
    message: Option<&str>,
    include_column: bool,
) -> String {
    let locations = group
        .iter()
        .map(|member| {
            let file = member
                .location
                .as_ref()
                .map_or(member.file.as_ref(), |project| project.display.as_str());
            let location = if include_column {
                format!("{file}:{}:{}", member.body.line, member.body.column)
            } else {
                format!("{file}:{}", member.body.line)
            };
            match &member.body.title {
                Some(title) => format!("{title:?} at {location}"),
                None => location,
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    with_message(message, format!("{kind}: {locations}. {DEFAULT_GUIDANCE}"))
}
