use super::super::{directives, next_line_rule_part, LineCommentScanState};
use super::{named_rule, record, DisableDirective, InvocationObserver};
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum LineMode {
    Inline { track_quotes: bool },
    LeadingOnly,
}

impl LineMode {
    pub(super) fn slot(self) -> usize {
        match self {
            Self::Inline { track_quotes } => usize::from(track_quotes),
            Self::LeadingOnly => 2,
        }
    }
}

#[derive(Default)]
pub(super) struct LineDirectives {
    pub(super) next: FxHashMap<u32, Box<str>>,
    pub(super) inline: FxHashMap<u32, Box<str>>,
    scan_inline: bool,
    scan_next: bool,
    lexical_next: bool,
    state: LineCommentScanState,
    offset: usize,
    scanned_line: u32,
}

impl LineDirectives {
    pub(super) fn new(source: &str, mode: LineMode, lexical_next: bool) -> Self {
        let (scan_inline, scan_next) = directives::line_markers(source);
        Self {
            scan_inline: scan_inline && mode != LineMode::LeadingOnly,
            scan_next,
            lexical_next: scan_next && lexical_next,
            state: LineCommentScanState {
                track_quotes: mode != LineMode::Inline { track_quotes: false },
                ..Default::default()
            },
            offset: source.len() - source.trim_start_matches('\u{FEFF}').len(),
            ..Default::default()
        }
    }

    pub(super) fn covers(&self, source: &str, line: u32) -> bool {
        line <= self.scanned_line
            || self.offset == source.len()
            || !(self.scan_inline || self.scan_next)
    }

    pub(super) fn scan_through(&mut self, source: &str, line: u32, observer: Option<&InvocationObserver>) {
        let start_line = self.scanned_line;
        let remaining = line.saturating_sub(start_line);
        if remaining == 0 || self.offset == source.len() || !(self.scan_inline || self.scan_next) {
            return;
        }
        for raw in source[self.offset..]
            .split_inclusive('\n')
            .take(remaining as usize)
        {
            self.offset += raw.len();
            self.scanned_line += 1;
            let text = raw
                .strip_suffix('\n')
                .map_or(raw, |text| text.strip_suffix('\r').unwrap_or(text));
            let comment = (self.scan_inline || self.lexical_next)
                .then(|| crate::codebase::ts_source::line_comment_start(text, &mut self.state))
                .flatten();
            if let Some(part) = comment
                .filter(|_| self.scan_inline)
                .and_then(|(start, kind)| directives::comment_rule_part(text, start, kind))
            {
                insert_named_rule(&mut self.inline, self.scanned_line, part);
            }
            if self.scan_next {
                let next = if self.lexical_next {
                    comment.and_then(|(start, _)| directives::leading_next_line_rule_part(text, start))
                } else {
                    next_line_rule_part(text)
                };
                if let Some(part) = next {
                    insert_named_rule(&mut self.next, self.scanned_line, part);
                }
            }
        }
        let visits = u64::from(self.scanned_line - start_line);
        record(observer, "suppression.line_visits", visits);
        if self.scan_inline || self.lexical_next {
            record(observer, "suppression.lexer_line_visits", visits);
        }
    }

    pub(super) fn matching(&self, rule: &str, line: u32) -> Option<DisableDirective> {
        let previous = line - 1;
        if previous != 0 && self.next.get(&previous).is_some_and(|part| named_rule(part) == rule) {
            return Some(DisableDirective::NextLine { line: previous });
        }
        self.inline
            .get(&line)
            .is_some_and(|part| named_rule(part) == rule)
            .then_some(DisableDirective::Line { line })
    }
}

fn insert_named_rule(rules: &mut FxHashMap<u32, Box<str>>, line: u32, part: &str) {
    let rule = named_rule(part);
    if !rule.is_empty() {
        rules.insert(line, part.into());
    }
}

#[cfg(test)]
#[path = "../tests.rs"]
mod tests;
