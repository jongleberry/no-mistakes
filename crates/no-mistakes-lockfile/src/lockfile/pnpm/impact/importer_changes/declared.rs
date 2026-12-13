use super::super::PnpmLocator;
use super::{BTreeMap, BTreeSet, PnpmImpactImporter};

type Index = BTreeMap<PnpmLocator, Vec<(String, String)>>;
type Bindings<'a> = BTreeSet<(&'a str, &'a str)>;

#[derive(Clone, Copy)]
pub(in super::super) struct Declared<'a> {
    before: &'a Index,
    after: &'a Index,
}

impl<'a> Declared<'a> {
    pub(in super::super) fn new(before: &'a Index, after: &'a Index) -> Self {
        Self { before, after }
    }

    pub(in super::super) fn reversed(self) -> Self {
        Self::new(self.after, self.before)
    }

    pub(in super::super) fn matches(
        self,
        old: &Bindings<'_>,
        new: &Bindings<'_>,
    ) -> (BTreeSet<String>, bool) {
        let mut names = BTreeSet::new();
        for (index, left, right) in [(self.before, old, new), (self.after, new, old)] {
            for &(name, version) in left.difference(right) {
                let key = PnpmLocator {
                    name: name.into(),
                    version: version.into(),
                    peer_context: String::new(),
                };
                if index
                    .range(key..)
                    .next()
                    .is_some_and(|(locator, _)| locator.name == name && locator.version == version)
                {
                    names.insert(name.to_owned());
                }
            }
        }
        let complete = old
            .symmetric_difference(new)
            .all(|(name, _)| names.contains(*name));
        (names, complete)
    }
}

// Optional probes cover public hoists. Skip workspaces that explicitly pin
// another resolution while retaining importers without their own declaration.
pub(in super::super) fn scope_optional(
    importers: &[PnpmImpactImporter],
    names: &mut BTreeSet<String>,
    paths: &mut BTreeMap<String, BTreeSet<String>>,
) {
    let mut pinned = BTreeMap::<_, BTreeSet<_>>::new();
    for importer in importers {
        for dep in super::super::importer_dependencies(importer) {
            if names.contains(&dep.alias) {
                pinned.entry(&dep.alias).or_default().insert(&importer.path);
            }
        }
    }
    for (name, owners) in pinned {
        let eligible: BTreeSet<_> = importers
            .iter()
            .filter(|importer| !owners.contains(&importer.path))
            .map(|importer| importer.path.clone())
            .collect();
        if eligible.is_empty() {
            names.remove(name);
        } else {
            paths.insert(name.clone(), eligible);
        }
    }
}
