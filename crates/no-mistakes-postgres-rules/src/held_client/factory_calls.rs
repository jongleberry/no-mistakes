//! Which calls reach a configured `{ module, export }` entry, for rules that
//! find the call sites themselves.
use super::entry_map::{EntryMap, PathIndex};
use super::model::{CallSite, CallTarget, FileId, FileProjection, ProjectProjection};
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
        let paths = PathIndex::build(project);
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
        for site in sites_at(self.project.file(file), span) {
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
        let sites = sites_at(self.project.file(file), span);
        if sites.is_empty() {
            return false;
        }
        sites.into_iter().all(|site| {
            self.entries
                .iter()
                .filter_map(|entry| entry.resolve(self.project, file, site))
                .any(&pred)
        })
    }
}

fn sites_at(file: &FileProjection, span: (u32, u32)) -> Vec<&CallSite> {
    let mut known = Vec::new();
    let mut unknown = Vec::new();
    for site in file
        .call_sites
        .iter()
        .filter(|site| (site.offset, site.end) == span)
    {
        if matches!(site.target, CallTarget::Unknown) {
            unknown.push(site);
        } else {
            known.push(site);
        }
    }
    if known.is_empty() {
        unknown
    } else {
        known
    }
}
