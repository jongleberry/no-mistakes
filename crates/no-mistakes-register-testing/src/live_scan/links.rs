//! A temporary directory can contain a link back into the live checkout.
use no_mistakes_rules_testing::test_no_live_repository_scan::links::targets;
use no_mistakes_rules_testing::test_no_live_repository_scan::pattern;
mod traversal;
use super::{owned::path_provenance, reachable::Scope, sources::Active};
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::dependencies::graph::{
    KnownCallTargetRef, ResolvedCallSite, TsFactLookup,
};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::PathOrigin;
use no_mistakes_core::fx::FxHashMap;
use std::path::{Path, PathBuf};

type Destinations = FxHashMap<Vec<u32>, Vec<Vec<String>>>;
pub(super) use pattern::ScanLiteral;

#[derive(Default)]
pub(super) struct Links(FxHashMap<PathBuf, Destinations>);

#[derive(PartialEq)]
enum Exposure {
    None,
    Possible,
    Live,
}

impl Links {
    pub(super) fn collect(graph: &DepGraph, active: &Active<'_>, facts: &dyn TsFactLookup) -> Self {
        let mut files = FxHashMap::<PathBuf, FxHashMap<Vec<u32>, targets::Index>>::default();
        for (index, site) in graph.resolved_call_sites().iter().enumerate() {
            if !active.reachable(index)
                || !site.targets().any(|candidate| {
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
                })
            {
                continue;
            }
            let Some(ts) = facts.get_ts_facts(&site.file) else {
                continue;
            };
            let Some(paths) = path_provenance(ts) else {
                continue;
            };
            let args = paths
                .arg_paths
                .get(&site.offset)
                .into_iter()
                .chain(paths.arg_unproven.get(&site.offset))
                .flatten();
            let target = args
                .clone()
                .find(|(i, _)| *i == 0)
                .map(|(_, path)| path.as_ref());
            let value = paths
                .relative_parent_targets
                .get(&site.offset)
                .map(String::as_str);
            for (_, destination) in args.filter(|(i, _)| *i == 1) {
                for (index, dest) in destination.atoms().iter().enumerate() {
                    if !dest.temp_sites.is_empty() {
                        files
                            .entry(site.file.to_path_buf())
                            .or_default()
                            .entry(dest.temp_sites.clone())
                            .or_default()
                            .record(destination, index, target, value);
                    }
                }
            }
        }
        Self(
            files
                .into_iter()
                .map(|(file, roots)| {
                    (
                        file,
                        roots
                            .keys()
                            .map(|id| (id.clone(), targets::escaping(&roots, id)))
                            .collect(),
                    )
                })
                .collect(),
        )
    }

    pub(super) fn escapes_pattern(
        &self,
        file: &Path,
        root: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        literal: Option<ScanLiteral<'_>>,
        prefix: &[String],
    ) -> bool {
        self.exposure(file, root, site, facts, literal, prefix) != Exposure::None
    }

    fn exposure(
        &self,
        file: &Path,
        root: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        literal: Option<ScanLiteral<'_>>,
        prefix: &[String],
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
        let (pattern, original) = match literal {
            Some(literal) => (literal.pattern(prefix), Some(literal.value())),
            None => {
                let Some(scan) = super::provenance::scan_origin(ts, site) else {
                    return Exposure::None;
                };
                (pattern::scan(scan, prefix), None)
            }
        };
        let traversal = traversal::Traversal::new(site, ts, &pattern, original);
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

impl Scope {
    pub(super) fn verdict(
        &self,
        scan: super::enumerators::Scan,
        origin: Option<&PathOrigin>,
        site: &ResolvedCallSite,
        dirs: &[&str],
        root: &Path,
        facts: &dyn TsFactLookup,
    ) -> (super::Verdict, bool) {
        use super::Verdict;
        if scan == super::enumerators::Scan::Unresolved {
            return (
                Verdict::Unresolved("the receiver of this call is not resolved"),
                false,
            );
        }
        let classify = || super::provenance::classify_scan(origin, site, dirs, root);
        match origin.map(|path| self.links.exposure(&site.file, path, site, facts, None, &[])) {
            Some(Exposure::Live) => (Verdict::Live("a glob that can follow a symlink outside the temporary directory"), false),
            Some(Exposure::Possible) => match classify() {
                live @ Verdict::Live(_) => (live, false),
                _ => (Verdict::Unresolved("globby versions differ on whether ignore-file discovery follows this directory link"), false),
            },
            _ => (classify(), true),
        }
    }
}
