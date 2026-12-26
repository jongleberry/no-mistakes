//! What the ownership pass keeps about each file: the packages that compile it
//! and why it cannot be judged statically.
use super::super::syntax::{self, macros::conditions::Kind};
use super::super::RustTestFacts;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super) struct TargetOwners {
    pub(in super::super) builds: FxHashMap<PathBuf, super::build::BuildFiles>,
    pub(in super::super) files: FxHashMap<PathBuf, Vec<PathBuf>>,
    shared_refs: Vec<(PathBuf, PathBuf, Vec<String>)>,
    /// Uncertain files that several packages compile.
    shared: BTreeSet<PathBuf>,
    pub(in super::super) shared_includes: Vec<SharedIncludeRefs>,
    why: FxHashMap<PathBuf, (Kind, Option<usize>)>,
}

pub(in super::super) struct SharedIncludeRefs {
    pub(in super::super) file: PathBuf,
    pub(in super::super) owners: Vec<PathBuf>,
    pub(in super::super) fixture_refs: Vec<String>,
    pub(in super::super) includes: Vec<syntax::IncludeDecl>,
}

impl TargetOwners {
    // A manifest-relative reference must resolve against each compiling package.
    pub(in super::super) fn shared_readers(
        &self,
    ) -> impl Iterator<Item = (&Path, &Path, &Vec<String>)> {
        self.shared_refs
            .iter()
            .map(|(file, owner, refs)| (file.as_path(), owner.as_path(), refs))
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
        if let Some(source) = parsed.filter(|p| shared.is_some() && !p.fixture_refs.is_empty()) {
            for owner in &self.files[file] {
                if self
                    .builds
                    .get(owner)
                    .is_some_and(|b| b.files.contains(file))
                {
                    self.shared_refs.push((
                        file.to_owned(),
                        owner.clone(),
                        source.fixture_refs.clone(),
                    ));
                }
            }
        }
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

    /// Each uncertain file that several packages compile, with those packages.
    pub fn shared_uncertain_files(&self) -> impl Iterator<Item = (&Path, &[PathBuf])> {
        let owners = &self.target_owners;
        owners.shared.iter().filter_map(|file| {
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
