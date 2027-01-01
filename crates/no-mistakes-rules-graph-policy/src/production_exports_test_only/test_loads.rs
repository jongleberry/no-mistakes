use super::{config::Selection, traversal::Consumers, CheckFactMap, DepGraph, Path, TsFactLookup};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::fx::FxHashMap;

/// A selector site identifies only a line and specifier. Every matching
/// occurrence must be a literal import before we can classify the site.
#[derive(Default)]
pub(super) struct TestLoads<'a> {
    sites: FxHashMap<&'a Path, FxHashMap<(&'a str, usize), bool>>,
}

impl<'a> TestLoads<'a> {
    pub(super) fn collect(facts: &'a CheckFactMap, selection: &Selection) -> Self {
        let mut result = Self::default();
        for file in facts.graph_file_universe() {
            let Some(ts) = facts.get_ts_facts(file) else {
                continue;
            };
            if !ts
                .imports
                .iter()
                .any(|i| i.kind == ImportKind::Dynamic && !i.computed)
                || !selection.test(file)
            {
                continue;
            }
            let sites = result.sites.entry(file.as_path()).or_default();
            for import in &ts.imports {
                let key = (import.specifier.as_str(), import.line as usize);
                *sites.entry(key).or_insert(true) &=
                    import.kind == ImportKind::Dynamic && !import.computed;
            }
        }
        result
    }

    pub(super) fn settle(&self, graph: &DepGraph, consumers: &mut Consumers) {
        // A module load cannot prove a particular sibling was read. Once a
        // named test consumer is known, another test cannot add production use.
        if consumers.files.is_empty() {
            return;
        }
        consumers.unknown.retain(|(file, target)| {
            let Some(sites) = self.sites.get(file.as_path()) else {
                return true;
            };
            let evidence = graph.unknown_selector_sites(file, target);
            // A companion typeof import in the same test cannot add a
            // production consumer either. Keep standalone type gaps intact.
            let mut literal = false;
            for site in evidence {
                match site.reason {
                    "type import selector" => continue,
                    "dynamic or require selector"
                        if sites.get(&(site.specifier.as_str(), site.line)) == Some(&true) =>
                    {
                        literal = true;
                    }
                    _ => return true,
                }
            }
            !literal
        });
    }
}
