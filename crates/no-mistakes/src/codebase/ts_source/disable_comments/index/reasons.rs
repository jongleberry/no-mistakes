use super::{DisableCommentIndex, DisableDirective};
use no_mistakes_rule_kernel::suppression::{SuppressionDirective, SuppressionDirectiveKind};

pub(super) type FileDirective = (u32, Option<Box<str>>);

pub(super) fn rule_reason<'a>(part: &'a str, rule: &str) -> Option<&'a str> {
    if super::named_rule(part) != rule {
        return None;
    }
    let suffix = part[rule.len()..].trim_start();
    let reason = suffix.strip_prefix(':').unwrap_or(suffix).trim();
    (!reason.is_empty()).then_some(reason)
}

impl<S: AsRef<str>> DisableCommentIndex<S> {
    pub(crate) fn line_reason(
        &self,
        rule: &str,
        line: u32,
        track_quotes: bool,
    ) -> Option<(String, SuppressionDirective)> {
        let directive = match self.matching(rule, Some(line), track_quotes)? {
            DisableDirective::File { line } => SuppressionDirective {
                kind: SuppressionDirectiveKind::File,
                line: line as usize,
            },
            DisableDirective::Line { line } => SuppressionDirective {
                kind: SuppressionDirectiveKind::Line,
                line: line as usize,
            },
            DisableDirective::NextLine { line } => SuppressionDirective {
                kind: SuppressionDirectiveKind::NextLine,
                line: line as usize,
            },
        };
        Some((
            self.directive_reason(rule, &directive, track_quotes)?,
            directive,
        ))
    }

    pub(crate) fn directive_reason(
        &self,
        rule: &str,
        directive: &SuppressionDirective,
        track_quotes: bool,
    ) -> Option<String> {
        let line = u32::try_from(directive.line).ok()?;
        let finding_line = match directive.kind {
            SuppressionDirectiveKind::File => None,
            SuppressionDirectiveKind::Line => Some(line),
            SuppressionDirectiveKind::NextLine => line.checked_add(1),
        };
        match (
            directive.kind,
            self.matching(rule, finding_line, track_quotes)?,
        ) {
            (SuppressionDirectiveKind::File, DisableDirective::File { line: matched })
                if matched == line =>
            {
                self.header
                    .get()?
                    .get(rule)?
                    .1
                    .as_deref()
                    .map(str::to_owned)
            }
            (SuppressionDirectiveKind::Line, DisableDirective::Line { line: matched })
            | (SuppressionDirectiveKind::NextLine, DisableDirective::NextLine { line: matched })
                if matched == line =>
            {
                let lines = self.lines[usize::from(track_quotes)].get()?.read().ok()?;
                let entries = if directive.kind == SuppressionDirectiveKind::Line {
                    &lines.inline
                } else {
                    &lines.next
                };
                rule_reason(entries.get(&line)?, rule).map(str::to_owned)
            }
            _ => None,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "reasons_tests.rs"]
mod tests;
