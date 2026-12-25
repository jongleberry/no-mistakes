//! Which calls reach a configured `{ module, export }` entry, for rules that
//! find the call sites themselves.
use super::entry_map::{paths_to_files, EntryMap};
use super::model::{CallTarget, FileId, ProjectProjection};
use rustc_hash::FxHashMap;

pub struct EntryCalls<'a, V> {
    project: &'a ProjectProjection,
    /// One map per entry, so two entries that name the same function are both
    /// seen.
    entries: Vec<EntryMap<V>>,
}

impl<'a, V: Clone> EntryCalls<'a, V> {
    pub fn from_entries(
        project: &'a ProjectProjection,
        entries: impl IntoIterator<Item = ((String, String), V)>,
    ) -> Self {
        let paths = paths_to_files(project);
        let entries = entries
            .into_iter()
            .map(|(key, value)| {
                let entry = FxHashMap::from_iter([(key, value)]);
                EntryMap::build(project, &paths, &entry)
            })
            .collect();
        Self { project, entries }
    }

    /// The configured entry reached by the call spanning `span`, when every
    /// known target of that call matches and every matching entry agrees.
    pub fn resolve(&self, file: FileId, span: (u32, u32)) -> Option<&V>
    where
        V: PartialEq,
    {
        let mut found = None;
        for site in self.project.file(file).call_sites.iter().filter(|site| {
            (site.offset, site.end) == span && !matches!(site.target, CallTarget::Unknown)
        }) {
            let mut matched = false;
            for value in self
                .entries
                .iter()
                .filter_map(|entry| entry.resolve(self.project, file, site))
            {
                if found.is_some_and(|previous| previous != value) {
                    return None;
                }
                found = Some(value);
                matched = true;
            }
            if !matched {
                return None;
            }
        }
        found
    }

    /// Whether every known target of the call spanning `span` matches at least
    /// one configured entry satisfying `pred`.
    pub fn matches(&self, file: FileId, span: (u32, u32), pred: impl Fn(&V) -> bool) -> bool {
        let mut saw_known = false;
        for site in self.project.file(file).call_sites.iter().filter(|site| {
            (site.offset, site.end) == span && !matches!(site.target, CallTarget::Unknown)
        }) {
            saw_known = true;
            let matched = self
                .entries
                .iter()
                .filter_map(|entry| entry.resolve(self.project, file, site))
                .any(&pred);
            if !matched {
                return false;
            }
        }
        saw_known
    }
}
