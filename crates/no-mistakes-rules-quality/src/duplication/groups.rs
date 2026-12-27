use super::{partner_file, CloneMatch, CloneSpan};
use std::collections::{BTreeMap, BTreeSet};

type Position<'a> = (&'a str, u32, u32);

fn position(span: &CloneSpan) -> Position<'_> {
    (&span.file, span.start_offset, span.end_offset)
}

/// Only a shared *whole* occurrence connects matches. Two separate routines
/// copied between the same files, or overlapping ranges, remain distinct.
pub(super) fn components<'a>(
    matches: impl Iterator<Item = &'a CloneMatch>,
) -> Vec<Vec<&'a CloneMatch>> {
    let mut adjacent = BTreeMap::<_, Vec<_>>::new();
    for pair in matches {
        adjacent
            .entry(position(&pair.first))
            .or_default()
            .push(pair);
        adjacent
            .entry(position(&pair.second))
            .or_default()
            .push(pair);
    }
    let mut groups = Vec::new();
    while let Some(&start) = adjacent.keys().next() {
        let mut pending = vec![start];
        let mut group = Vec::new();
        while let Some(current) = pending.pop() {
            if let Some(neighbors) = adjacent.remove(&current) {
                for pair in neighbors {
                    let first = position(&pair.first);
                    let second = position(&pair.second);
                    // Visit an edge once even if its endpoints have other neighbors.
                    if current == first {
                        group.push(pair);
                        pending.push(second);
                    } else {
                        pending.push(first);
                    }
                }
            }
        }
        groups.push(group);
    }
    groups
}

pub(super) struct Occurrences<'a>(BTreeMap<Position<'a>, usize>);

impl<'a> Occurrences<'a> {
    pub(super) fn new(matches: impl Iterator<Item = &'a CloneMatch>) -> Self {
        let spans = matches
            .flat_map(|pair| [&pair.first, &pair.second])
            .map(|span| (position(span), &span.fingerprint))
            .collect::<BTreeMap<_, _>>();
        let mut counts = BTreeMap::new();
        let mut ordinals = BTreeMap::new();
        for (key, fingerprint) in spans {
            let ordinal = counts.entry((key.0, fingerprint)).or_insert(0);
            *ordinal += 1;
            ordinals.insert(key, *ordinal);
        }
        Self(ordinals)
    }

    pub(super) fn target(&self, spans: &[CloneSpan]) -> String {
        // Encode paths losslessly, including punctuation that looks like a separator.
        let members = spans
            .iter()
            .map(|span| (&span.file, &span.fingerprint, self.0[&position(span)]))
            .collect::<Vec<_>>();
        format!("group:{}", serde_json::to_string(&members).unwrap())
    }
}

pub(super) fn members(group: &[&CloneMatch]) -> Vec<CloneSpan> {
    let mut members = BTreeMap::new();
    for span in group.iter().flat_map(|pair| [&pair.first, &pair.second]) {
        // The same span can have different unmatched lines in different gap joins.
        let member = members.entry(position(span)).or_insert(span);
        if span.matched_lines > member.matched_lines {
            *member = span;
        }
    }
    members.into_values().cloned().collect()
}

/// Include every member when auditing stale entries for deleted or unscanned files.
pub fn clone_files(file: &str, target: &str) -> Vec<String> {
    let mut files = BTreeSet::from([file.to_owned()]);
    if let Some(group) = target
        .strip_prefix("group:")
        .and_then(|raw| serde_json::from_str::<Vec<(String, String, usize)>>(raw).ok())
    {
        files.extend(group.into_iter().map(|(file, _, _)| file));
    } else if let Some(other) = partner_file(target) {
        files.insert(other.to_owned());
    }
    files.into_iter().collect()
}
