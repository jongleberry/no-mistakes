use super::{
    directives, named_rule, next_line_rule_part, scan_file_directives, DisableDirective,
    LineCommentScanState,
};
use crate::diagnostics::InvocationObserver;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use rustc_hash::FxHashMap;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};
#[path = "index/reasons.rs"]
mod reasons;
use reasons::{rule_reason, FileDirective};

pub struct DisableCommentIndex<S> {
    source: S,
    observer: Option<Arc<InvocationObserver>>,
    header: OnceLock<HashMap<Box<str>, FileDirective>>,
    lexical_next: bool,
    lines: [OnceLock<RwLock<LineDirectives>>; 2],
}

impl<S: AsRef<str>> DisableCommentIndex<S> {
    pub(crate) fn new(source: S) -> Self {
        Self::new_observed(source, None)
    }

    pub(crate) fn new_observed(source: S, observer: Option<Arc<InvocationObserver>>) -> Self {
        Self {
            source,
            observer,
            header: OnceLock::new(),
            lexical_next: false,
            lines: Default::default(),
        }
    }

    pub(crate) fn with_lexical_next_line(mut self) -> Self {
        self.lexical_next = true;
        self
    }

    pub(crate) fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        let source = self.source.as_ref();
        let observer = self.observer.as_deref();
        let header = self.header.get_or_init(|| {
            record(observer, "suppression.header_builds", 1);
            let mut header = HashMap::new();
            scan_file_directives(source, |line, part| {
                let rule = named_rule(part);
                if !rule.is_empty() && !header.contains_key(rule) {
                    header.insert(rule.into(), (line, rule_reason(part, rule).map(Into::into)));
                }
                false
            });
            header
        });
        if let Some((line, _)) = header.get(rule) {
            return Some(DisableDirective::File { line: *line });
        }
        if rule.is_empty() || named_rule(rule) != rule {
            return directives::matching_disable_directive_tracking(
                source,
                line,
                rule,
                track_quotes,
            );
        }
        let line = line.filter(|&line| line != 0)?;
        let lock = self.lines[usize::from(track_quotes)].get_or_init(|| {
            record(observer, "suppression.line_index_builds", 1);
            RwLock::new(LineDirectives::new(source, track_quotes, self.lexical_next))
        });
        {
            let lines = lock.read().expect("disable comment index lock poisoned");
            if lines.covers(source, line) {
                return lines.matching(rule, line);
            }
        }
        let mut lines = lock.write().expect("disable comment index lock poisoned");
        lines.scan_through(source, line, observer);
        lines.matching(rule, line)
    }
}

impl<S: AsRef<str>> SuppressionIndex for DisableCommentIndex<S> {
    fn matching(&self, rule: &str, line: Option<u32>, track_quotes: bool) -> Option<DisableDirective> {
        self.matching(rule, line, track_quotes)
    }
}

#[derive(Default)]
struct LineDirectives {
    next: FxHashMap<u32, Box<str>>,
    inline: FxHashMap<u32, Box<str>>,
    scan_inline: bool,
    scan_next: bool,
    lexical_next: bool,
    state: LineCommentScanState,
    offset: usize,
    scanned_line: u32,
}

impl LineDirectives {
    fn new(source: &str, track_quotes: bool, lexical_next: bool) -> Self {
        let (scan_inline, scan_next) = directives::line_markers(source);
        Self {
            scan_inline,
            scan_next,
            lexical_next: scan_next && lexical_next,
            state: LineCommentScanState {
                track_quotes,
                ..Default::default()
            },
            offset: source.len() - source.trim_start_matches('\u{FEFF}').len(),
            ..Default::default()
        }
    }

    fn covers(&self, source: &str, line: u32) -> bool {
        line <= self.scanned_line
            || self.offset == source.len()
            || !(self.scan_inline || self.scan_next)
    }

    fn scan_through(&mut self, source: &str, line: u32, observer: Option<&InvocationObserver>) {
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
                .then(|| super::line_comment_start(text, &mut self.state))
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

    fn matching(&self, rule: &str, line: u32) -> Option<DisableDirective> {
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

fn record(observer: Option<&InvocationObserver>, metric: &'static str, count: u64) {
    if let Some(observer) = observer {
        observer.increment(metric, count);
    }
}

#[cfg(test)]
mod tests;
