use super::{Mappings, Rule};
use std::collections::BTreeSet;

impl Mappings {
    pub fn possible_source(&self, url: Option<&str>) -> bool {
        self.rules
            .iter()
            .any(|rule| url.is_none_or(|path| possible(rule, path)))
    }

    // This walk only explains missed edges. Keep the unexpanded destination
    // pattern as the key so cycles cannot create an unbounded series of URLs.
    pub(crate) fn possible_targets(&self, browser: &str) -> BTreeSet<&str> {
        let mut targets = BTreeSet::new();
        let mut pending = vec![browser.to_owned()];
        while let Some(path) = pending.pop() {
            for rule in self.rules.iter() {
                let Some(target) = rule.destination.as_deref().filter(|s| s.starts_with('/'))
                else {
                    continue;
                };
                if !targets.contains(target) && possible(rule, &path) {
                    targets.insert(target);
                    pending.push(format!("{}{target}", self.mount));
                }
            }
        }
        targets
    }
}

// A literal mismatch before any unknown segment rules out a candidate.
// Later segments may have shifted because a capture can span multiple parts.
fn possible(rule: &Rule, path: &str) -> bool {
    let Some(source) = &rule.source else {
        return true;
    };
    let mut parts = crate::matcher::pattern_segments(source).into_iter();
    for segment in crate::matcher::reference_segments(path) {
        if segment.contains("${") || segment.starts_with(':') {
            return true;
        }
        let Some(part) = parts.next() else {
            return false;
        };
        if part.starts_with(':') {
            return true;
        }
        if !part.eq_ignore_ascii_case(segment) {
            return false;
        }
    }
    parts.next().is_none_or(|part| part.starts_with(':'))
}
