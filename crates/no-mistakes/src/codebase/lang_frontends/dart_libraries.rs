//! The files that a Dart file can take a name from, and what is not known.
use super::super::facts::LangFactMap;
use super::directives::DartLink;
use super::header::{DartGap, DartHeader, GapScope};
use ignored::IgnoredFiles;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[path = "dart_ignored.rs"]
mod ignored;

type Links = BTreeMap<PathBuf, Vec<(DartLink, PathBuf)>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct DartLibrary {
    imports: BTreeSet<usize>,
    exports: BTreeSet<usize>,
    gaps: Vec<usize>,
}

/// A library is a file and its parts, and names are visible per library.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DartLibraries {
    by_file: BTreeMap<PathBuf, usize>,
    libraries: Vec<DartLibrary>,
    /// Sorted by file and line.
    gaps: Vec<DartGap>,
}

impl DartLibraries {
    fn new(links: &Links, gaps: Vec<DartGap>) -> Self {
        let mut index = Self::default();
        let parts = parts_both_ways(links);
        for path in links.keys() {
            if index.by_file.contains_key(path) {
                continue;
            }
            let id = index.libraries.len();
            index.libraries.push(DartLibrary::default());
            let mut pending = vec![path.as_path()];
            while let Some(file) = pending.pop() {
                if index.by_file.insert(file.to_path_buf(), id).is_none() {
                    pending.extend(parts.get(file).into_iter().flatten());
                }
            }
        }
        for (path, targets) in links {
            let library = &mut index.libraries[index.by_file[path]];
            for (link, target) in targets {
                let target = index.by_file[target];
                match link {
                    DartLink::Import => library.imports.insert(target),
                    DartLink::Export => library.exports.insert(target),
                    DartLink::Part | DartLink::PartOf => continue,
                };
            }
        }
        for (id, gap) in gaps.iter().enumerate() {
            index.libraries[index.by_file[&gap.file]].gaps.push(id);
        }
        index.gaps = gaps;
        index
    }

    pub(crate) fn library_of(&self, file: &Path) -> Option<usize> {
        self.by_file.get(file).copied()
    }

    /// The library of `file`, those it imports or exports, and everything these
    /// pass on through `export`. Exports can form a cycle.
    pub(crate) fn visible_from(&self, file: &Path) -> BTreeSet<usize> {
        let Some(own) = self.library_of(file) else {
            return BTreeSet::new();
        };
        let library = &self.libraries[own];
        let mut visible = BTreeSet::from([own]);
        let mut pending: Vec<usize> = library.imports.union(&library.exports).copied().collect();
        while let Some(next) = pending.pop() {
            if visible.insert(next) {
                pending.extend(&self.libraries[next].exports);
            }
        }
        visible
    }

    pub(crate) fn gaps(&self) -> &[DartGap] {
        &self.gaps
    }

    /// The gaps that can hide a link from `file` to a known file: those of its own
    /// library, and what the libraries that it sees do not pass on.
    pub(crate) fn gaps_seen_from(&self, file: &Path) -> Vec<&DartGap> {
        let own = self.library_of(file);
        let seen = self.visible_from(file).into_iter().flat_map(|library| {
            let gaps = self.libraries[library].gaps.iter();
            let gaps = gaps
                .map(|id| &self.gaps[*id])
                .filter(|gap| gap.hides_dependency());
            gaps.filter(move |gap| own == Some(library) || gap.scope != GapScope::Library)
        });
        seen.collect()
    }
}

/// A part whose `part of` gives a library name is known only from the `part` of
/// that library, so each link counts from both ends.
fn parts_both_ways(links: &Links) -> BTreeMap<&Path, Vec<&Path>> {
    let mut parts = BTreeMap::<&Path, Vec<&Path>>::new();
    for (path, targets) in links {
        let is_part = |link: &DartLink| matches!(link, DartLink::Part | DartLink::PartOf);
        for (_, target) in targets.iter().filter(|(link, _)| is_part(link)) {
            parts.entry(path).or_default().push(target);
            parts.entry(target).or_default().push(path);
        }
    }
    parts
}

/// Keep the links that lead to one file with facts, as import edges and as
/// libraries. Every other one is a gap: a link by name only would be a guess.
pub(super) fn link_libraries(facts: &mut LangFactMap, root: &Path, packages: &[PathBuf]) {
    let mut ignored = IgnoredFiles::new(root, packages);
    let files = facts.files.iter_mut();
    let headers: Vec<(PathBuf, DartHeader)> = files
        .map(|(path, file)| (path.clone(), *std::mem::take(&mut file.dart)))
        .collect();
    let (mut links, mut gaps, mut named) = (Links::new(), Vec::new(), Vec::new());
    for (path, header) in headers {
        gaps.extend(header.gaps);
        named.extend(header.part_of_name.map(|name| (path.clone(), name)));
        let mut targets = Vec::new();
        for reach in header.reaches {
            let mut found = reach.paths.clone();
            found.retain(|target| facts.files.contains_key(target));
            let mut hidden = reach.paths.iter().filter(|_| found.is_empty());
            let hidden = hidden.find(|path| ignored.contains(path));
            let why = match found.len() {
                1 => {
                    targets.extend(found.pop().map(|target| (reach.link, target)));
                    continue;
                }
                0 if hidden.is_some() => "is there, but Git ignores it",
                0 => "names a file that was not read: it is missing, ignored by git, or outside `tests.dart.packages`",
                _ => "names a file in several packages with the same name",
            };
            let detail = format!("`{}` {why}", reach.uri);
            let mut gap = DartGap::new(&path, reach.line, Some(reach.link), detail);
            if found.is_empty() {
                gap.ignored = hidden.cloned();
                gap.missing = reach.paths;
            }
            gaps.push(gap);
        }
        links.insert(path, targets);
    }
    let owned: BTreeSet<&PathBuf> = links
        .values()
        .flatten()
        .filter(|(link, _)| *link == DartLink::Part)
        .map(|(_, target)| target)
        .collect();
    for (path, (line, name)) in named {
        if !owned.contains(&path) {
            let detail = format!("no library that was read has this file as a part of `{name}`");
            gaps.push(DartGap::new(&path, line, Some(DartLink::PartOf), detail));
        }
    }
    for path in &facts.unread_files {
        let detail = "the file could not be read".to_string();
        gaps.push(DartGap::new(path, 1, None, detail));
    }
    for (path, file) in &mut facts.files {
        let targets: BTreeSet<_> = links[path].iter().map(|(_, target)| target).collect();
        file.resolved_imports = targets.into_iter().cloned().collect();
    }
    let unread = facts.unread_files.iter();
    links.extend(unread.map(|path| (path.clone(), Vec::new())));
    gaps.sort();
    gaps.dedup();
    facts.dart_libraries = std::sync::Arc::new(DartLibraries::new(&links, gaps));
}
