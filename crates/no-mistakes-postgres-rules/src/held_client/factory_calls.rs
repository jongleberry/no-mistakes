//! Which calls open a configured transaction factory, for rules that find the
//! handle themselves.
use super::entry_map::{paths_to_files, EntryMap};
use super::factory_options::CompiledTransactionFactory;
use super::model::{CallTarget, FileId, ProjectProjection};
use rustc_hash::FxHashMap;

pub struct FactoryCalls<'a> {
    project: &'a ProjectProjection,
    /// One map per entry, so two entries that name the same function are both
    /// seen.
    factories: Vec<EntryMap<CompiledTransactionFactory>>,
}

impl<'a> FactoryCalls<'a> {
    pub fn new(
        project: &'a ProjectProjection,
        factories: &FxHashMap<(String, String), CompiledTransactionFactory>,
    ) -> Self {
        let paths = paths_to_files(project);
        let factories = factories
            .iter()
            .map(|(key, factory)| {
                let entry = FxHashMap::from_iter([(key.clone(), factory.clone())]);
                EntryMap::build(project, &paths, &entry)
            })
            .collect();
        Self { project, factories }
    }

    /// The factory opened by the call starting at `offset`, when every known
    /// target of that call is a factory and every matching entry agrees.
    pub fn resolve(&self, file: FileId, offset: u32) -> Option<&CompiledTransactionFactory> {
        let mut found = None;
        for site in self
            .project
            .file(file)
            .call_sites
            .iter()
            .filter(|site| site.offset == offset && !matches!(site.target, CallTarget::Unknown))
        {
            let mut matched = false;
            for factory in self
                .factories
                .iter()
                .filter_map(|entry| entry.resolve(self.project, file, site))
            {
                if found.is_some_and(|previous| previous != factory) {
                    return None;
                }
                found = Some(factory);
                matched = true;
            }
            if !matched {
                return None;
            }
        }
        found
    }
}
