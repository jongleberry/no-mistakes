use super::{Member, PendingFinding, Report, RuleFinding};
use crate::codebase::rules::test_no_duplicate_bodies::{baseline, RULE_ID};
use crate::fx::FxHashMap;

const DEFAULT_GUIDANCE: &str =
    "Merge these cases into one test or make each assert something different.";

impl<'a> Report<'a> {
    pub(super) fn push(
        &mut self,
        kind: &'static str,
        anchor: &'a Member<'a>,
        group: &[&'a Member<'a>],
    ) {
        self.pending.push(PendingFinding {
            kind,
            anchor,
            group: group.to_vec(),
        });
    }

    pub(super) fn finish(self) -> Vec<RuleFinding> {
        let guidance = self.message.unwrap_or(DEFAULT_GUIDANCE);
        let rendered: Vec<_> = self
            .pending
            .iter()
            .map(|entry| format_message(entry.kind, &entry.group, guidance, false))
            .collect();
        let mut counts: FxHashMap<(&str, usize, &str), usize> = FxHashMap::default();
        for (entry, message) in self.pending.iter().zip(&rendered) {
            *counts
                .entry((entry.anchor.file.as_ref(), entry.anchor.body.line, message))
                .or_default() += 1;
        }
        let mut findings = Vec::with_capacity(self.pending.len());
        for (entry, default_message) in self.pending.iter().zip(&rendered) {
            let collides = counts
                .get(&(
                    entry.anchor.file.as_ref(),
                    entry.anchor.body.line,
                    default_message,
                ))
                .is_some_and(|count| *count > 1);
            let message = if collides {
                format_message(entry.kind, &entry.group, guidance, true)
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
                    entry.anchor,
                    &entry.group,
                );
            }
            findings.push(finding);
        }
        findings
    }
}

fn format_message(
    kind: &str,
    group: &[&Member<'_>],
    guidance: &str,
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
    format!("{kind}: {locations}. {guidance}")
}
