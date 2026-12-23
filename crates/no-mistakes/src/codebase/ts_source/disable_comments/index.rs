use super::{
    directives, named_rule, scan_file_directives, DisableDirective,
};
use crate::diagnostics::InvocationObserver;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};
#[path = "index/lines.rs"]
mod lines;
#[path = "index/reasons.rs"]
mod reasons;
use lines::{LineDirectives, LineMode};
pub(crate) use reasons::project_directive;
pub(super) use reasons::rule_reason;
use reasons::FileDirective;

pub struct DisableCommentIndex<S> {
    source: S,
    observer: Option<Arc<InvocationObserver>>,
    header: OnceLock<HashMap<Box<str>, FileDirective>>,
    lexical_next: bool,
    lines: [OnceLock<RwLock<LineDirectives>>; 3],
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
        self.matching_lines(rule, line, LineMode::Inline { track_quotes })
    }

    /// Leaves out same-line comments, which a caller with a host grammar finds itself.
    pub(crate) fn matching_leading(&self, rule: &str, line: Option<u32>) -> Option<DisableDirective> {
        self.matching_lines(rule, line, LineMode::LeadingOnly)
    }

    fn matching_lines(
        &self,
        rule: &str,
        line: Option<u32>,
        mode: LineMode,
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
                mode != LineMode::Inline { track_quotes: false },
            );
        }
        let line = line.filter(|&line| line != 0)?;
        let lock = self.lines[mode.slot()].get_or_init(|| {
            record(observer, "suppression.line_index_builds", 1);
            RwLock::new(LineDirectives::new(source, mode, self.lexical_next))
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

fn record(observer: Option<&InvocationObserver>, metric: &'static str, count: u64) {
    if let Some(observer) = observer {
        observer.increment(metric, count);
    }
}

