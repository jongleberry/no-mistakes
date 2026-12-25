//! Compare statement keys file by file, using optional text hashes when present.
use super::sql_counts::{parse_key, Key};
use std::collections::{BTreeMap, BTreeSet};

/// A file with statements on both sides that cannot be fully matched by hash.
struct Unclear<'a> {
    file: String,
    larger: usize,
    smaller: usize,
    objects: Vec<&'a String>,
}

/// Objects of `larger` that `smaller` lacks.
pub(super) struct Surplus<'a> {
    objects: Vec<&'a String>,
    unclear: Vec<Unclear<'a>>,
}

/// Named objects keep their key, so each difference is a change.
pub(super) fn named<'a>(
    larger: &'a BTreeSet<String>,
    smaller: &'a BTreeSet<String>,
) -> Surplus<'a> {
    Surplus {
        objects: larger.difference(smaller).collect(),
        unclear: Vec::new(),
    }
}

/// Match statements per file: by `(position, hash)`, then by `hash` (multiset).
pub(super) fn positions<'a>(
    larger: &'a BTreeSet<String>,
    smaller: &'a BTreeSet<String>,
) -> Surplus<'a> {
    let others = by_file(smaller);
    let mut objects = Vec::new();
    let mut unclear = Vec::new();
    for (file, mut all) in by_file(larger) {
        let larger_count = all.len();
        let Some(prev) = others.get(&file) else {
            objects.append(&mut all);
            continue;
        };
        if larger_count <= prev.len() {
            continue;
        }
        all.sort_by_key(|object| parse_key(object).map(|key| key.line));
        match match_file(all, prev) {
            Ok(mut certain) => objects.append(&mut certain),
            Err(missing) => unclear.push(Unclear {
                file,
                larger: larger_count,
                smaller: prev.len(),
                objects: missing,
            }),
        }
    }
    objects.sort_unstable();
    Surplus { objects, unclear }
}

fn match_file<'a>(
    larger: Vec<&'a String>,
    smaller: &[&'a String],
) -> Result<Vec<&'a String>, Vec<&'a String>> {
    let mut exact = BTreeMap::<(&str, &str), usize>::new();
    let mut hashes = BTreeMap::<&str, usize>::new();
    let mut hashed_prev = Vec::<(&str, &str)>::new();
    let mut unhashed = Vec::<&str>::new();
    for raw in smaller {
        match parse_key(raw) {
            Some(Key {
                position,
                hash: Some(hash),
                ..
            }) => {
                *exact.entry((position, hash)).or_default() += 1;
                *hashes.entry(hash).or_default() += 1;
                hashed_prev.push((position, hash));
            }
            Some(key) => unhashed.push(key.position),
            None => unhashed.push(raw.as_str()),
        }
    }
    let parsed: Vec<_> = larger
        .into_iter()
        .map(|raw| (raw, parse_key(raw)))
        .collect();
    let mut after_exact = Vec::with_capacity(parsed.len());
    for (raw, key) in parsed {
        let matched = key.as_ref().and_then(|k| k.hash.map(|h| (k.position, h)));
        if let Some(pair) = matched {
            if let Some(count) = exact.get_mut(&pair).filter(|c| **c > 0) {
                *count -= 1;
                if let Some(h) = hashes.get_mut(pair.1) {
                    *h -= 1;
                }
                continue;
            }
        }
        after_exact.push((raw, key));
    }
    let mut surplus = Vec::with_capacity(after_exact.len());
    for (raw, key) in after_exact {
        if let Some(hash) = key.as_ref().and_then(|k| k.hash) {
            if let Some(count) = hashes.get_mut(hash).filter(|c| **c > 0) {
                *count -= 1;
                continue;
            }
        }
        surplus.push((raw, key));
    }
    let prev_hashed_left = hashes.values().any(|&count| count > 0);
    if unhashed.is_empty() && !prev_hashed_left {
        return Ok(surplus.into_iter().map(|(raw, _)| raw).collect());
    }
    let mut prev_positions: BTreeSet<&str> = unhashed.into_iter().collect();
    for (position, hash) in hashed_prev {
        if let Some(exact_left) = exact.get_mut(&(position, hash)).filter(|c| **c > 0) {
            if let Some(hash_left) = hashes.get_mut(hash).filter(|c| **c > 0) {
                *exact_left -= 1;
                *hash_left -= 1;
                prev_positions.insert(position);
            }
        }
    }
    let missing: Vec<_> = surplus
        .iter()
        .filter(|(raw, key)| {
            let pos = key.as_ref().map_or(raw.as_str(), |k| k.position);
            !prev_positions.contains(pos)
        })
        .map(|(raw, _)| *raw)
        .collect();
    if missing.is_empty() {
        Err(surplus.into_iter().map(|(raw, _)| raw).collect())
    } else {
        Err(missing)
    }
}

fn by_file(objects: &BTreeSet<String>) -> BTreeMap<String, Vec<&String>> {
    let mut files = BTreeMap::<_, Vec<_>>::new();
    for object in objects {
        let file = parse_key(object).map_or_else(|| object.clone(), |key| key.file.to_owned());
        files.entry(file).or_default().push(object);
    }
    files
}

impl<'a> Surplus<'a> {
    /// Objects that are certain come first, so a finding prefers one of them.
    pub(super) fn iter(&self) -> impl Iterator<Item = &'a String> + '_ {
        let unclear = self.unclear.iter().flat_map(|file| &file.objects);
        self.objects.iter().chain(unclear).copied()
    }

    pub(super) fn added(&self) -> String {
        self.describe("added objects", |file, positions| {
            format!(
                "{} rose from {} to {} (not in the baseline: {positions}; a new statement can also be at another line, usually just above)",
                file.file, file.smaller, file.larger
            )
        })
    }

    pub(super) fn removed(&self) -> String {
        self.describe("removed objects", |file, positions| {
            format!(
                "{} fell from {} to {} (only in the baseline: {positions}; a removed statement can also have been at another line, usually just above)",
                file.file, file.larger, file.smaller
            )
        })
    }

    fn describe(&self, label: &str, explain: impl Fn(&Unclear<'_>, String) -> String) -> String {
        let certain =
            (!self.objects.is_empty()).then(|| format!("{label}: {}", join(&self.objects)));
        let unclear = self
            .unclear
            .iter()
            .map(|file| explain(file, join(&file.objects)));
        certain
            .into_iter()
            .chain(unclear)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn join(objects: &[&String]) -> String {
    let names: Vec<_> = objects.iter().map(|object| object.as_str()).collect();
    names.join(", ")
}
