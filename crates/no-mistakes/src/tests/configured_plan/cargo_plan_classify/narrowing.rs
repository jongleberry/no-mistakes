//! Which uncertain files can observe a change. Without proof, every file that
//! was selected before stays selected.
use super::scope::crate_owner;
use super::{owner_pkg_dir, CargoPlanView};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, RustUncertainty, RustUncertaintyReach,
};
use no_mistakes::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(in super::super) struct Narrowing<'a> {
    facts: &'a RustTestFacts,
    changed: PathSet,
    /// Why every uncertain file must be kept, when the change does not prove
    /// which packages it belongs to.
    pub(in super::super) kept_because: Option<&'static str>,
    /// Packages the changed packages depend on, or that depend on them.
    related: PathSet,
    /// Packages that can expand a macro that reads, and the file defining it.
    tainted: FxHashMap<PathBuf, &'a Path>,
    /// A reading macro that no package is known to own.
    unbounded: Option<&'a Path>,
}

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
        let mut tainted = FxHashMap::default();
        let mut unbounded = None;
        for file in &facts.reading_macro_files {
            let mut defining = facts.shared_owners(file).to_vec();
            if defining.is_empty() {
                defining.extend(crate_owner(facts, file));
            }
            if defining.is_empty() {
                unbounded.get_or_insert(file.as_path());
            }
            for package in defining {
                for dependent in graph.transitive_dependents(&package) {
                    tainted.entry(dependent).or_insert(file.as_path());
                }
            }
        }
        Self {
            facts,
            changed: changed.iter().chain(deleted).cloned().collect(),
            kept_because,
            related,
            tainted,
            unbounded,
        }
    }

    /// Whether `file`, compiled by `packages`, can observe the change.
    pub(in super::super) fn reaches(&self, file: &Path, packages: &[PathBuf]) -> bool {
        let items = self.facts.uncertainties.get(file);
        let Some(items) = items.or_else(|| self.facts.shared_uncertainties.get(file)) else {
            return true;
        };
        if items
            .iter()
            .any(|item| item.reach == RustUncertaintyReach::AnyFile)
        {
            return true;
        }
        let reads = self.facts.static_reads.get(file);
        if reads.is_some_and(|reads| reads.iter().any(|(t, _)| self.changed.contains(t))) {
            return true;
        }
        let macros = items
            .iter()
            .any(|item| item.reach == RustUncertaintyReach::RelatedPackages);
        macros && (self.macro_that_reads(packages).is_some() || self.related_to(packages))
    }

    fn related_to(&self, packages: &[PathBuf]) -> bool {
        packages.is_empty()
            || packages.iter().any(|package| {
                !self.facts.workspace_deps.packages.contains_key(package)
                    || self.related.contains(package)
            })
    }

    fn macro_that_reads(&self, packages: &[PathBuf]) -> Option<&'a Path> {
        let expanded = packages
            .iter()
            .find_map(|package| self.tainted.get(package).copied());
        self.unbounded.or(expanded)
    }

    /// Whether only the packages that run `file` are affected by it: it cannot
    /// read, and the change proves which packages it belongs to.
    pub(in super::super) fn bounded(&self, file: &Path) -> bool {
        let any_file = |item: &RustUncertainty| item.reach == RustUncertaintyReach::AnyFile;
        let items = self.facts.uncertainties.get(file);
        self.kept_because.is_none() && items.is_some_and(|items| !items.iter().any(any_file))
    }

    /// The macro definition that alone keeps a file bounded by dependencies.
    pub(in super::super) fn kept_for_macro(
        &self,
        file: &Path,
        packages: &[PathBuf],
    ) -> Option<&'a Path> {
        let items = self.facts.uncertainties.get(file)?;
        let bounded = items
            .iter()
            .all(|item| item.reach == RustUncertaintyReach::RelatedPackages);
        self.macro_that_reads(packages)
            .filter(|_| bounded && !self.related_to(packages))
    }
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
