//! What the ownership pass keeps about each file: the packages that compile it
//! and why it cannot be judged statically.
use super::super::syntax::{self, macros::conditions::Kind};
use super::super::RustTestFacts;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(in super::super) struct OwnershipInput<'a, 'b> {
    pub(in super::super) files: &'a [PathBuf],
    pub(in super::super) inventory: &'a PathSet,
    pub(in super::super) roots: &'b PathSet,
    pub(in super::super) external: &'b [(PathBuf, PathBuf)],
    pub(in super::super) graph: &'b super::super::WorkspaceDepGraph,
    pub(in super::super) raw: &'b FxHashMap<PathBuf, toml::Value>,
    pub(in super::super) packages: &'a FxHashMap<PathBuf, super::Package>,
    pub(in super::super) links: Option<&'b super::super::super::LinkedInputs>,
    pub(in super::super) failed_manifests_empty: bool,
}

pub(super) fn check_std_feature_cfg(
    file: &Path,
    owner: &Path,
    package: &super::Package,
    raw: &FxHashMap<PathBuf, toml::Value>,
    parsed: Option<&mut syntax::Parsed>,
) {
    if let Some(source) = parsed.filter(|p| p.std_feature_cfg) {
        // Only modern editions resolve absolute paths via the extern prelude.
        if package.legacy(|| Some(file))
            || source
                .bindings
                .iter()
                .any(|binding| binding.name == "std" && binding.path.import.is_none())
            || raw
                .get(owner)
                .is_none_or(super::super::manifests::workspace_deps::binds_std)
        {
            source.unjudgeable_test_macro = true;
            source.unresolved_fixture_read = true;
            let kind = Kind::UnjudgeableMacro;
            source.why.note(kind, None);
        }
    }
}

#[derive(Default)]
pub(in super::super) struct TargetOwners {
    pub(in super::super) builds: FxHashMap<PathBuf, super::build::BuildFiles>,
    pub(in super::super) files: FxHashMap<PathBuf, Vec<PathBuf>>,
    pub(super) dispatch: Vec<super::dispatch::Attachment>,
    pub(super) shared: BTreeSet<PathBuf>,
    pub(in super::super) shared_includes: Vec<SharedIncludeRefs>,
    pub(in super::super) bench_only_shared: PathSet,
    pub(super) why: FxHashMap<PathBuf, (Kind, Option<usize>)>,
}

pub(in super::super) struct SharedIncludeRefs {
    pub(in super::super) file: PathBuf,
    pub(in super::super) owners: Vec<PathBuf>,
    pub(in super::super) fixture_refs: Vec<String>,
    pub(in super::super) includes: Vec<syntax::IncludeDecl>,
}

impl TargetOwners {
    pub(in super::super) fn build_files(&self) -> PathSet {
        self.builds
            .values()
            .flat_map(|build| build.files.iter().cloned())
            .collect()
    }

    pub(in super::super) fn is_build_fragment(&self, file: &Path, owner: &Path) -> bool {
        self.builds
            .get(owner)
            .is_some_and(|build| build.fragments.contains(file))
    }

    pub(super) fn record(
        &mut self,
        file: &Path,
        parsed: Option<&syntax::Parsed>,
        sources: &SourceStore,
    ) {
        let why = match parsed {
            Some(parsed) => parsed.why.get(),
            None => Some((Kind::ParseFailure, sources.rust_parse_error_line(file))),
        };
        if let Some(why) = why {
            self.why.insert(file.to_path_buf(), why);
        }
    }

    pub(in super::super) fn clear_why(&mut self, file: &Path) {
        self.why.remove(file);
    }

    /// A file that several packages compile has no single owner, so it is kept
    /// apart when it cannot be judged statically.
    pub(super) fn record_shared(
        &mut self,
        file: &Path,
        parsed: Option<&syntax::Parsed>,
        sources: &SourceStore,
    ) {
        let shared = self.files.get(file).filter(|owners| owners.len() > 1);
        if let (Some(owners), Some(parsed)) = (
            shared,
            parsed.filter(|p| !p.fixture_refs.is_empty() || !p.includes.is_empty()),
        ) {
            self.shared_includes.push(SharedIncludeRefs {
                file: file.to_path_buf(),
                owners: owners.clone(),
                fixture_refs: parsed.fixture_refs.clone(),
                includes: parsed.includes.clone(),
            });
        }
        let uncertain = parsed.is_none_or(|parsed| {
            parsed.unresolved_fixture_read
                || parsed.unjudgeable_test_macro
                || parsed.unjudgeable_include
        });
        if shared.is_some() && uncertain {
            self.shared.insert(file.to_path_buf());
            self.record(file, parsed, sources);
        }
    }
}

impl RustTestFacts {
    /// What keeps `path` from being judged statically, as the rest of a
    /// sentence that starts with the file name.
    pub fn condition(&self, path: &Path) -> Option<String> {
        let include = self.unjudgeable_include_files.contains(path);
        let why = self.target_owners.why.get(path).copied();
        // An include that resolves to no file is found after the parse.
        let why = why.filter(|(kind, _)| !(include && *kind == Kind::MacroDefinition));
        let Some((kind, line)) = why else {
            return include.then(|| "has an include Cargo cannot resolve".to_string());
        };
        let what = match kind {
            Kind::UnjudgeableMacro => "contains a macro invocation Cargo cannot judge statically",
            Kind::UnjudgeableInclude => "has an include Cargo cannot resolve",
            Kind::UnresolvedRead => "has an unresolved fixture read",
            Kind::ParseFailure => "could not be parsed statically",
            Kind::MacroDefinition => "defines a macro",
        };
        Some(match line {
            Some(line) => format!("{what} at line {line}"),
            None => what.to_string(),
        })
    }

    /// Uncertain files compiled by several packages, excluding bench-only files.
    pub fn shared_uncertain_files(&self) -> impl Iterator<Item = (&Path, &[PathBuf])> {
        let owners = &self.target_owners;
        owners
            .shared
            .iter()
            .filter(|file| !self.bench_only_files.contains(*file))
            .filter_map(|file| {
                let packages = owners.files.get(file)?;
                Some((file.as_path(), packages.as_slice()))
            })
    }

    /// Every package directory known to compile `path`.
    pub fn owners_of<'a>(&'a self, path: &'a Path) -> Option<&'a [PathBuf]> {
        self.target_owners.files.get(path).map(Vec::as_slice)
    }
}

pub(in super::super) fn find_owner<'a>(
    path: &'a Path,
    target_owners: &'a TargetOwners,
    crates: &FxHashMap<PathBuf, super::Package>,
) -> Option<&'a Path> {
    if let Some(owners) = target_owners.files.get(path) {
        return match owners.as_slice() {
            [owner] => Some(owner),
            _ => None,
        };
    }
    path.ancestors()
        .find(|ancestor| crates.contains_key(*ancestor))
}

pub(in super::super) fn record_owner(owners: &mut TargetOwners, file: PathBuf, owner: &Path) {
    let recorded = owners.files.entry(file).or_default();
    if !recorded.iter().any(|existing| existing == owner) {
        recorded.push(owner.to_path_buf());
    }
}

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub fn parse_rust_for_test(file: &Path, sources: &SourceStore) -> bool {
    super::parse(file, sources).is_some()
}
