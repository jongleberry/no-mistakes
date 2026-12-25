//! Compare statement positions file by file, because a baseline holds no text.
use super::sql_counts::location;
use std::collections::{BTreeMap, BTreeSet};

/// A file with statements on both sides: its changed positions can belong to
/// statements that moved, and a changed statement can have a position that
/// both sides share.
struct Unclear {
    file: String,
    larger: usize,
    smaller: usize,
}

/// Objects of `larger` that `smaller` lacks.
pub(super) struct Surplus<'a> {
    objects: Vec<&'a String>,
    unclear: Vec<Unclear>,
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

/// A statement's key changes when it moves, so only files with more statements
/// in `larger` are named, and only a file that `smaller` lacks is certain.
pub(super) fn positions<'a>(
    larger: &'a BTreeSet<String>,
    smaller: &'a BTreeSet<String>,
) -> Surplus<'a> {
    let others = by_file(smaller);
    let mut objects = Vec::new();
    let mut unclear = Vec::new();
    for (file, mut all) in by_file(larger) {
        let larger = all.len();
        let count = others.get(&file).map_or(0, Vec::len);
        if larger <= count {
            continue;
        }
        if count == 0 {
            objects.append(&mut all);
            continue;
        }
        unclear.push(Unclear {
            file,
            larger,
            smaller: count,
        });
    }
    objects.sort_unstable();
    Surplus { objects, unclear }
}

fn by_file(objects: &BTreeSet<String>) -> BTreeMap<String, Vec<&String>> {
    let mut files = BTreeMap::<_, Vec<_>>::new();
    for object in objects {
        let file = location(object).map_or_else(|| object.clone(), |(file, _)| file);
        files.entry(file).or_default().push(object);
    }
    files
}

impl<'a> Surplus<'a> {
    pub(super) fn iter(&self) -> impl Iterator<Item = &'a String> + '_ {
        self.objects.iter().copied()
    }

    /// Prefer a certain statement location; otherwise point at line 1 of the first file that rose.
    pub(super) fn location(&self) -> Option<(String, usize)> {
        self.objects
            .iter()
            .find_map(|object| location(object))
            .or_else(|| self.unclear.first().map(|file| (file.file.clone(), 1)))
    }

    pub(super) fn added(&self) -> String {
        self.describe("added objects", |file| {
            format!(
                "{} rose from {} to {}",
                file.file, file.smaller, file.larger
            )
        })
    }

    pub(super) fn removed(&self) -> String {
        self.describe("removed objects", |file| {
            format!(
                "{} fell from {} to {}",
                file.file, file.larger, file.smaller
            )
        })
    }

    fn describe(&self, label: &str, explain: impl Fn(&Unclear) -> String) -> String {
        let certain =
            (!self.objects.is_empty()).then(|| format!("{label}: {}", join(&self.objects)));
        let unclear = self.unclear.iter().map(explain);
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
