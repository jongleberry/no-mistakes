//! A temporary directory can contain a link back into the live checkout.
use super::{owned::path_provenance, reachable::Scope, site_source_node, DepGraph};
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite, TsFactLookup};
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Links(FxHashMap<PathBuf, FxHashMap<u32, Vec<Vec<String>>>>);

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
                for dest in destination.atoms() {
                    let Some(id) = dest.temp_offset else { continue };
                    if paths.iter().any(|(i, target)| {
                        *i == 0
                            && target.temp_offset == Some(id)
                            && !target.dynamic
                            && !target.segments.iter().any(|part| part == "..")
                    }) {
                        continue;
                    }
                    links
                        .0
                        .entry(site.file.clone())
                        .or_default()
                        .entry(id)
                        .or_default()
                        .push(dest.segments.clone());
                }
            }
        }
        links
    }

    pub(super) fn escapes(
        &self,
        file: &Path,
        root: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
    ) -> bool {
        let Some(links) = self.0.get(file) else {
            return false;
        };
        let args = facts
            .get_ts_facts(&site.file)
            .and_then(|ts| call_argument_values(ts, site.offset));
        let options = args.and_then(|args| args.values.get(1));
        if !super::enumerators::is_glob(site) {
            return false;
        }
        let follows = follows_links(site, options);
        let pattern = args.and_then(|args| args.path.as_ref());
        root.atoms().iter().any(|atom| {
            let Some(destinations) = atom.temp_offset.and_then(|id| links.get(&id)) else {
                return false;
            };
            pattern.is_some_and(|pattern| {
                pattern.atoms().iter().any(|scan| {
                    let mut prefix = Vec::new();
                    if scan.anchor != PathAnchor::Temp {
                        prefix.extend_from_slice(&atom.segments);
                    }
                    let cwd = scan
                        .glob_cwd_len
                        .unwrap_or_default()
                        .min(scan.segments.len());
                    prefix.extend_from_slice(&scan.segments[..cwd]);
                    let pattern = &scan.segments[cwd..];
                    let fixed = pattern
                        .iter()
                        .take_while(|part| !part.contains(['*', '?']))
                        .count();
                    prefix.extend_from_slice(&pattern[..fixed]);
                    // A parameter cwd marks the combined path dynamic even for a flat glob.
                    let descends = pattern.is_empty()
                        || fixed + 1 < pattern.len()
                        || pattern.last().is_some_and(|part| part == "**");
                    destinations.iter().any(|dest| {
                        // Opening a fixed directory follows it even when traversal skips links.
                        prefix.starts_with(dest)
                            || (follows && descends && dest.starts_with(&prefix))
                    })
                })
            })
        })
    }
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
    ) -> super::Verdict {
        match scan {
            super::Scan::Unresolved => {
                super::Verdict::Unresolved("the receiver of this call is not resolved")
            }
            super::Scan::Resolved
                if origin.is_some_and(|path| self.links.escapes(&site.file, path, site, facts)) =>
            {
                super::Verdict::Live(
                    "a glob that can follow a symlink outside the temporary directory",
                )
            }
            super::Scan::Resolved => super::provenance::classify_scan(origin, site, dirs, root),
        }
    }
}

fn follows_links(site: &ResolvedCallSite, options: Option<&ArgumentValue>) -> bool {
    site.targets().any(|candidate| {
        let KnownCallTargetRef::ModuleExport { specifier, .. } = candidate.target else {
            return false;
        };
        let (key, default) = match specifier {
            "fast-glob" | "globby" | "tinyglobby" => ("followSymbolicLinks", true),
            "glob" => ("follow", false),
            "node:fs" | "fs" | "node:fs/promises" | "fs/promises" => ("followSymlinks", false),
            _ => return false,
        };
        match options {
            None => default,
            Some(ArgumentValue::Object(map)) => match map.get(key) {
                None => default,
                Some(ArgumentValue::Scalar(serde_json::Value::Bool(value))) => *value,
                Some(_) => true,
            },
            Some(_) => true,
        }
    })
}
