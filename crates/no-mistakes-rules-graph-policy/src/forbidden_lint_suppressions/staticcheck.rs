//! Staticcheck interprets each check field as a Go filepath.Match pattern.
//! Check names have no path separators. Evaluate globs without expanding
//! them into possible names or backtracking through multiple stars.
use super::options::Options;
use std::collections::BTreeSet;
use std::iter::Peekable;
use std::str::Chars;

pub(super) fn targets<'a>(rules: &'a [String], options: &'a Options) -> Vec<&'a str> {
    let mut targets = BTreeSet::new();
    for rule in rules {
        if rule.bytes().all(|b| b == b'*') {
            if options.ban_blanket_disable {
                targets.insert("*");
            }
            continue;
        }
        if !rule.contains(['*', '?', '[', '\\']) {
            if options.banned("lint:ignore", rule) {
                targets.insert(rule.as_str());
            }
            continue;
        }
        let Some(pattern) = parse(rule) else { continue };
        for id in &options.rule_ids {
            if matches(&pattern, id, false) {
                targets.insert(id.as_str());
            }
        }
        // A protected prefix can cover unknown IDs. Preserve the pattern
        // as the target in that case instead of inventing an exact ID.
        if options
            .rule_prefixes
            .iter()
            .any(|prefix| matches(&pattern, prefix, true))
        {
            targets.insert(rule.as_str());
        }
    }
    targets.into_iter().collect()
}

enum Atom {
    Star,
    Any,
    Literal(char),
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

impl Atom {
    fn accepts(&self, c: char) -> bool {
        match self {
            Self::Star | Self::Any => true,
            Self::Literal(literal) => c == *literal,
            Self::Class { negated, ranges } => {
                ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&c)) != *negated
            }
        }
    }
}

// State i means that the pattern so far can consume i characters. Once
// the prefix is consumed, the remaining atoms may match any suffix.
fn matches(pattern: &[Atom], name: &str, prefix: bool) -> bool {
    let chars: Vec<_> = name.chars().collect();
    let mut state = vec![false; chars.len() + 1];
    state[0] = true;
    for atom in pattern {
        if matches!(atom, Atom::Star) {
            for i in 1..state.len() {
                state[i] = state[i] || state[i - 1];
            }
        } else {
            for i in (0..chars.len()).rev() {
                state[i + 1] = state[i] && atom.accepts(chars[i]);
            }
            state[0] = false;
        }
        if prefix && state[chars.len()] {
            return true;
        }
    }
    state[chars.len()]
}

fn parse(pattern: &str) -> Option<Vec<Atom>> {
    let mut input = pattern.chars().peekable();
    let mut atoms = Vec::new();
    while let Some(c) = input.next() {
        atoms.push(match c {
            '*' => Atom::Star,
            '?' => Atom::Any,
            '\\' => Atom::Literal(input.next()?),
            '[' => class(&mut input)?,
            _ => Atom::Literal(c),
        });
    }
    Some(atoms)
}

fn class(input: &mut Peekable<Chars<'_>>) -> Option<Atom> {
    let negated = input.next_if_eq(&'^').is_some();
    let mut ranges = Vec::new();
    while input.next_if_eq(&']').is_none() {
        let lo = endpoint(input)?;
        let hi = if input.next_if_eq(&'-').is_some() {
            endpoint(input)?
        } else {
            lo
        };
        if lo <= hi {
            ranges.push((lo, hi));
        }
    }
    (!ranges.is_empty()).then_some(Atom::Class { negated, ranges })
}

fn endpoint(input: &mut Peekable<Chars<'_>>) -> Option<char> {
    match input.next()? {
        '-' | ']' => None,
        '\\' => input.next(),
        c => Some(c),
    }
}

pub(super) fn finding_targets<'a>(
    comment: &'a super::Suppression,
    options: &'a super::options::Options,
) -> Vec<&'a str> {
    if matches!(
        comment.directive.as_str(),
        "lint:ignore" | "lint:file-ignore"
    ) {
        return targets(&comment.rules, options);
    }
    if comment.directive.starts_with('@') {
        return vec![&comment.directive];
    }
    if comment.rules.is_empty() {
        return if options.ban_blanket_disable {
            vec!["*"]
        } else {
            Vec::new()
        };
    }
    let mut out: Vec<&str> = comment
        .rules
        .iter()
        .filter(|v| options.banned(&comment.directive, v))
        .map(String::as_str)
        .collect();
    if options.ban_blanket_disable
        && (comment.directive.starts_with("swiftlint:disable") || comment.directive == "nolint")
        && comment.rules.iter().any(|v| v == "all")
        && !out.contains(&"all")
    {
        out.push("*");
    }
    out
}
