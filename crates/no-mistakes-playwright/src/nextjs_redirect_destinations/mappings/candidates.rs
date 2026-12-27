use super::{Mappings, Rule};
use std::collections::BTreeSet;

impl Mappings {
    pub fn conditional_source(&self, path: &str) -> bool {
        self.rules
            .iter()
            .any(|rule| rule.conditional && rule.source.is_some() && rule.could_match(path))
    }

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

// Compare from both ends. A variable-width parameter can shift the
// middle, but cannot change a fixed prefix or suffix.
pub(super) fn compatible(left: &str, right: &str) -> bool {
    let left = crate::matcher::pattern_segments(left.trim_end_matches('/'));
    let right = crate::matcher::pattern_segments(right.trim_end_matches('/'));
    let (min_left, max_left) = bounds(&left);
    let (min_right, max_right) = bounds(&right);
    min_left <= max_right
        && min_right <= max_left
        && aligned(left.iter().zip(&right))
        && aligned(left.iter().rev().zip(right.iter().rev()))
}

fn aligned<'a>(pairs: impl Iterator<Item = (&'a &'a str, &'a &'a str)>) -> bool {
    pairs
        .take_while(|(x, y)| !variable(x) && !variable(y))
        .all(|(x, y)| compatible_part(x, y))
}

fn bounds(parts: &[&str]) -> (usize, usize) {
    let mut min = 0;
    let mut max = parts.len();
    for &part in parts {
        if !variable(part) || part == "*" || part.ends_with('+') {
            min += 1;
        }
        if variable(part) && !part.ends_with('?') {
            max = usize::MAX;
        }
    }
    (min, max)
}

fn alternatives(part: &str) -> Option<&str> {
    let (_, values) = part.strip_prefix(':')?.split_once('(')?;
    let values = values.strip_suffix(')')?;
    values
        .split('|')
        .all(|v| !v.is_empty() && v.bytes().all(super::literal_byte))
        .then_some(values)
}

fn variable(part: &str) -> bool {
    part.ends_with(['?', '*', '+'])
        || (part.contains('(')
            && !part.ends_with(r"(\d+)")
            && !part.ends_with("([0-9]+)")
            && alternatives(part).is_none())
}

fn compatible_part(a: &str, b: &str) -> bool {
    if a.starts_with(':') && (b.starts_with(':') || b.contains("${")) {
        return true;
    }
    let (pattern, value) = if b.starts_with(':') { (b, a) } else { (a, b) };
    if let Some(values) = alternatives(pattern) {
        return values.split('|').any(|v| v.eq_ignore_ascii_case(value));
    }
    !pattern.bytes().all(super::literal_byte) || pattern.eq_ignore_ascii_case(value)
}
