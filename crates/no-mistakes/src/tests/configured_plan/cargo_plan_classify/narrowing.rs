//! Which uncertain files can observe a change. A file stays selected unless it
//! is proven unable to.
use super::scope::crate_owner;
use super::{owner_pkg_dir, CargoPlanView};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, RustUncertainty, RustUncertaintyReach,
};
use no_mistakes::fx::{FxHashMap, PathSet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in super::super) struct Narrowing<'a> {
    facts: &'a RustTestFacts,
    changed: PathSet,
    /// Why every uncertain file must be kept, when the change does not prove
    /// which packages it belongs to.
    pub(in super::super) kept_because: Option<&'static str>,
    /// Packages the changed packages depend on, or that depend on them.
    related: PathSet,
    /// Packages that have, or depend on a package that has, a possible read.
    readers: FxHashMap<PathBuf, Read<'a>>,
    /// A possible read in a file that no package is known to own.
    unbounded: Option<Read<'a>>,
}

/// The file holding a possible read, and where.
pub(in super::super) type Read<'a> = (&'a Path, RustUncertainty);

impl<'a> Narrowing<'a> {
    pub(in super::super) fn new(
        root: &Path,
        facts: &'a RustTestFacts,
        view: &CargoPlanView,
        changed: &[PathBuf],
        deleted: &[PathBuf],
    ) -> Self {
        let graph = &facts.workspace_deps;
        let mut kept_because = None;
        if graph.dependency_overrides {
            kept_because = Some("Cargo dependency overrides make crate reachability uncertain");
        } else if !deleted.is_empty() {
            kept_because = Some("a changed file was deleted");
        }
        let mut owners = Vec::new();
        for path in changed {
            match narrow_owner(root, facts, view, path) {
                Some(owner) => owners.push(owner),
                None => {
                    kept_because.get_or_insert("a changed file was not an owned Rust source");
                }
            }
        }
        let mut related: PathSet = owners
            .iter()
            .flat_map(|owner| graph.transitive_dependents(owner))
            .collect();
        related.extend(
            graph
                .packages
                .keys()
                .filter(|package| {
                    let dependents = graph.transitive_dependents(package);
                    owners.iter().any(|owner| dependents.contains(owner))
                })
                .cloned(),
        );
        // The first reading file of each package stands for it.
        let mut reading: BTreeMap<PathBuf, Read<'a>> = BTreeMap::new();
        let mut unbounded = None;
        for (file, item) in &facts.reading_files {
            let mut packages = facts.shared_owners(file).to_vec();
            packages.extend(crate_owner(facts, file));
            if packages.is_empty() {
                unbounded.get_or_insert((file.as_path(), *item));
            }
            for package in packages {
                reading.entry(package).or_insert((file.as_path(), *item));
            }
        }
        let mut readers = FxHashMap::default();
        for (package, read) in reading {
            for dependent in graph.transitive_dependents(&package) {
                readers.entry(dependent).or_insert(read);
            }
        }
        Self {
            facts,
            changed: changed.iter().chain(deleted).cloned().collect(),
            kept_because,
            related,
            readers,
            unbounded,
        }
    }

    /// Whether `file`, compiled by `packages`, can observe the change.
    pub(in super::super) fn reaches(&self, file: &Path, packages: &[PathBuf]) -> bool {
        let Some(items) = self.items(file) else {
            return true;
        };
        if reads_anything(items) {
            return true;
        }
        let reads = self.facts.static_reads.get(file);
        if reads.is_some_and(|reads| reads.iter().any(|(t, _)| self.changed.contains(t))) {
            return true;
        }
        self.read_from(packages).is_some() || self.expands_related(items, packages)
    }

    fn items(&self, file: &Path) -> Option<&'a Vec<RustUncertainty>> {
        let owned = self.facts.uncertainties.get(file);
        owned.or_else(|| self.facts.shared_uncertainties.get(file))
    }

    // A macro expands code of related packages only.
    fn expands_related(&self, items: &[RustUncertainty], packages: &[PathBuf]) -> bool {
        let macros = items
            .iter()
            .any(|item| item.reach == RustUncertaintyReach::RelatedPackages);
        macros
            && (packages.is_empty()
                || packages.iter().any(|package| {
                    !self.facts.workspace_deps.packages.contains_key(package)
                        || self.related.contains(package)
                }))
    }

    /// A possible read in `packages` or in anything they depend on.
    fn read_from(&self, packages: &[PathBuf]) -> Option<Read<'a>> {
        let found = packages
            .iter()
            .find_map(|package| self.readers.get(package).copied());
        found.or(self.unbounded)
    }

    /// Whether only the packages that run `file` are affected by it: nothing it
    /// can call reads, and the change proves which packages it belongs to.
    pub(in super::super) fn bounded(&self, file: &Path, packages: &[PathBuf]) -> bool {
        self.kept_because.is_none()
            && self.items(file).is_some_and(|items| !reads_anything(items))
            && self.read_from(packages).is_none()
    }

    /// The possible read elsewhere that is the only reason `file` stays
    /// selected when Cargo dependencies alone would leave it out.
    pub(in super::super) fn kept_for_read(
        &self,
        file: &Path,
        packages: &[PathBuf],
    ) -> Option<Read<'a>> {
        let items = self.items(file)?;
        if reads_anything(items) || self.expands_related(items, packages) {
            return None;
        }
        self.read_from(packages)
    }
}

fn reads_anything(items: &[RustUncertainty]) -> bool {
    items
        .iter()
        .any(|item| item.reach == RustUncertaintyReach::AnyFile)
}

/// The package of a changed file, when only an existing Rust source that one
/// configured package owns may narrow the plan.
fn narrow_owner(
    root: &Path,
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
) -> Option<PathBuf> {
    let source = path.extension().is_some_and(|ext| ext == "rs") && path.is_file();
    let saved_input = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .any(|part| matches!(part.as_os_str().to_str(), Some("fixtures" | "test-cases")));
    if !source || saved_input || facts.shared_owners(path).len() > 1 {
        return None;
    }
    owner_pkg_dir(facts, view, path)
}
