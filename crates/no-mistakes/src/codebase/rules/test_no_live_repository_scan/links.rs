//! A temporary directory can contain a link back into the live checkout.
mod traversal;
use super::{owned::path_provenance, reachable::Scope, site_source_node, DepGraph};
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathOrigin};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

type Destinations = FxHashMap<Vec<u32>, Vec<Vec<String>>>;

#[derive(Default)]
pub(super) struct Links(FxHashMap<PathBuf, Destinations>);

#[derive(PartialEq)]
enum Exposure {
    None,
    Possible,
    Live,
}

impl Links {
    pub(super) fn collect(graph: &DepGraph, scope: &Scope, facts: &dyn TsFactLookup) -> Self {
        let mut links = Self::default();
        for site in graph.resolved_call_sites() {
            if !site.targets().any(|candidate| {
                let KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } = candidate.target
                else {
                    return false;
                };
                let path = export_path.strip_prefix("default.").unwrap_or(export_path);
                match specifier.strip_prefix("node:").unwrap_or(specifier) {
                    "fs" => matches!(path, "symlink" | "symlinkSync" | "promises.symlink"),
                    "fs/promises" => path == "symlink",
                    _ => false,
                }
            }) || !scope.sources.contains(&site_source_node(site))
            {
                continue;
            }
            let Some(paths) = facts
                .get_ts_facts(&site.file)
                .and_then(path_provenance)
                .and_then(|p| p.arg_paths.get(&site.offset))
            else {
                continue;
            };
            for (_, destination) in paths.iter().filter(|(i, _)| *i == 1) {
                for (index, dest) in destination.atoms().iter().enumerate() {
                    if dest.temp_sites.is_empty()
                        || paths
                            .iter()
                            .any(|(i, target)| *i == 0 && internal(target, destination, index))
                    {
                        continue;
                    }
                    links
                        .0
                        .entry(site.file.clone())
                        .or_default()
                        .entry(dest.temp_sites.clone())
                        .or_default()
                        .push(dest.segments.clone());
                }
            }
        }
        links
    }

    pub(super) fn escapes_pattern(
        &self,
        file: &Path,
        root: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        literal: Option<(&PathOrigin, &ArgumentValue)>,
    ) -> bool {
        self.exposure(file, root, site, facts, literal) != Exposure::None
    }

    fn exposure(
        &self,
        file: &Path,
        root: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        literal: Option<(&PathOrigin, &ArgumentValue)>,
    ) -> Exposure {
        let Some(links) = self.0.get(file) else {
            return Exposure::None;
        };
        if !super::enumerators::is_glob(site) {
            return Exposure::None;
        }
        let Some(ts) = facts.get_ts_facts(&site.file) else {
            return Exposure::None;
        };
        let Some(pattern) = literal
            .map(|(path, _)| path)
            .or_else(|| super::provenance::scan_origin(ts, site))
        else {
            return Exposure::None;
        };
        let traversal =
            traversal::Traversal::new(site, ts, pattern, literal.map(|(_, value)| value));
        let reaches = |modern| {
            root.atoms().iter().any(|atom| {
                (1..=atom.temp_sites.len()).any(|end| {
                    links
                        .get(&atom.temp_sites[..end])
                        .is_some_and(|destinations| {
                            pattern
                                .atoms()
                                .iter()
                                .any(|scan| traversal.reaches(atom, scan, destinations, modern))
                        })
                })
            })
        };
        let legacy = reaches(false);
        if traversal.version_dependent() && legacy != reaches(true) {
            Exposure::Possible
        } else if legacy {
            Exposure::Live
        } else {
            Exposure::None
        }
    }
}

// A matching set of possible roots alone does not prove that two
// independent choices picked the same one.
fn internal(target: &PathOrigin, destination: &PathOrigin, index: usize) -> bool {
    let targets = target.atoms();
    let destinations = destination.atoms();
    let dest = &destinations[index];
    let contained = |src: &PathOrigin| {
        src.temp_sites == dest.temp_sites
            && !src.dynamic
            && !src.segments.iter().any(|part| part == "..")
    };
    targets.iter().all(contained)
        || (targets.len() == destinations.len()
            && !dest.temp_choice.is_empty()
            && targets[index].temp_choice == dest.temp_choice
            && contained(&targets[index]))
}

impl Scope {
    pub(super) fn verdict(
        &self,
        scan: super::Scan,
        origin: Option<&PathOrigin>,
        site: &ResolvedCallSite,
        dirs: &[&str],
        root: &Path,
        facts: &dyn TsFactLookup,
    ) -> (super::Verdict, bool) {
        use super::Verdict;
        if scan == super::Scan::Unresolved {
            return (
                Verdict::Unresolved("the receiver of this call is not resolved"),
                false,
            );
        }
        let classify = || super::provenance::classify_scan(origin, site, dirs, root);
        match origin.map(|path| self.links.exposure(&site.file, path, site, facts, None)) {
            Some(Exposure::Live) => (Verdict::Live("a glob that can follow a symlink outside the temporary directory"), false),
            Some(Exposure::Possible) => match classify() {
                live @ Verdict::Live(_) => (live, false),
                _ => (Verdict::Unresolved("globby versions differ on whether ignore-file discovery follows this directory link"), false),
            },
            _ => (classify(), true),
        }
    }
}
