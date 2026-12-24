//! Which statements only undo a migration. A deployed database never runs them, so the replay
//! leaves them out.
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const BACK: [&str; 4] = ["down", "undo", "revert", "rollback"];
const FORWARD: [&str; 3] = ["up", "do", "deploy"];

/// The lines of each file that only undo a migration.
pub(super) struct Rollbacks(BTreeMap<String, Vec<Range<usize>>>);

impl Rollbacks {
    pub(super) fn find(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        let partners = Partners::of(files.iter().map(|(file, _)| *file));
        let lines = |file: &str, facts: &SqlSchemaFileFacts| {
            if partners.has_forward(file) {
                std::iter::once(0..usize::MAX).collect()
            } else {
                facts.rollback_lines.clone()
            }
        };
        let found = files
            .iter()
            .map(|(file, facts)| ((*file).to_owned(), lines(file, facts)));
        Self(found.filter(|(_, lines)| !lines.is_empty()).collect())
    }

    pub(super) fn contains(&self, file: &str, line: usize) -> bool {
        self.0
            .get(file)
            .is_some_and(|lines| lines.iter().any(|lines| lines.contains(&line)))
    }

    /// The facts of `file` without its rollback, as far as the replay reads them.
    pub(super) fn forward<'a>(
        &self,
        file: &str,
        facts: &'a SqlSchemaFileFacts,
    ) -> Cow<'a, SqlSchemaFileFacts> {
        if !self.0.contains_key(file) {
            return Cow::Borrowed(facts);
        }
        let runs = |line| !self.contains(file, line);
        let mut facts = facts.clone();
        facts.schema_events.retain(|event| runs(event.line));
        facts
            .unanalyzable_statements
            .retain(|statement| runs(statement.line));
        facts.dropped_indexes.retain(|drop| runs(drop.line));
        Cow::Owned(facts)
    }
}

/// What the forward half of a pair of files can be named: `001.do.sql` for `001.undo.sql`,
/// `up/` for `down/`. A file without a forward half may be an ordinary migration.
#[derive(Default)]
struct Partners {
    /// Folder and name, up to a word such as `up` or `do`.
    before_word: BTreeSet<(String, String)>,
    /// Folder and whole name.
    names: BTreeSet<(String, String)>,
    /// Folders that hold a file, and the forward folders above one.
    folders: BTreeSet<String>,
}

impl Partners {
    fn of<'a>(files: impl Iterator<Item = &'a str>) -> Self {
        let mut partners = Self::default();
        for file in files {
            let (folder, words) = split(file);
            for at in positions(&words, &FORWARD) {
                partners
                    .before_word
                    .insert((folder.join("/"), words[..at].join(".")));
            }
            for at in positions(&folder, &FORWARD) {
                partners.folders.insert(folder[..=at].join("/"));
            }
            partners.names.insert((folder.join("/"), words.join(".")));
            partners.folders.insert(folder.join("/"));
        }
        partners
    }

    fn has_forward(&self, file: &str) -> bool {
        let (folder, words) = split(file);
        let by_name = positions(&words, &BACK).any(|at| {
            let name = (folder.join("/"), words[..at].join("."));
            self.before_word.contains(&name) || at + 1 == words.len() && self.names.contains(&name)
        });
        by_name
            || positions(&folder, &BACK).any(|at| {
                let beside = |word: &str| [&folder[..at], &[word.to_owned()]].concat().join("/");
                self.folders.contains(&folder[..at].join("/"))
                    || FORWARD
                        .iter()
                        .any(|word| self.folders.contains(&beside(word)))
            })
    }
}

/// The folders of a file, and the words of its name without the extension.
fn split(file: &str) -> (Vec<String>, Vec<String>) {
    let file = file.to_ascii_lowercase();
    let (folder, name) = file.rsplit_once('/').unwrap_or(("", &file));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let owned = |part: &str| part.to_owned();
    let folders = folder.split('/').filter(|part| !part.is_empty());
    (
        folders.map(owned).collect(),
        stem.split(['.', '_', '-']).map(owned).collect(),
    )
}

fn positions<'a>(parts: &'a [String], words: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    (0..parts.len()).filter(|&at| words.contains(&parts[at].as_str()))
}
