//! A fixed directory is opened directly. Following links discovered below it
//! depends on the glob provider, its options and the remaining pattern.
use super::super::enumerators::node_callback_glob;
use no_mistakes_core::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
use no_mistakes_core::codebase::rules::call_policy::call_argument_values;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentValue, PathAnchor, PathOrigin,
};
use no_mistakes_rules_testing::test_no_live_repository_scan::links::{
    fast, fast::may_descend, tiny,
};

#[derive(Default)]
pub(super) struct Traversal<'a> {
    original: Option<&'a ArgumentValue>,
    tiny: Option<tiny::Crawl>,
    fast: fast::Fast,
    follows: bool,
    basename: bool,
    expands: bool,
}

impl<'a> Traversal<'a> {
    pub(super) fn new(
        site: &ResolvedCallSite,
        ts: &'a TsFileFacts,
        pattern: &PathOrigin,
        original: Option<&'a ArgumentValue>,
    ) -> Self {
        let args = call_argument_values(ts, site.offset);
        let options = args
            .and_then(|a| a.values.get(1))
            .filter(|_| !node_callback_glob(site, ts));
        let enabled = |key: &str, default| match options {
            None => default,
            Some(ArgumentValue::Object(map)) => match map.get(key) {
                None => default,
                Some(ArgumentValue::Scalar(serde_json::Value::Bool(value))) => *value,
                Some(_) => true,
            },
            Some(_) => true,
        };
        let mut policy = Self {
            original: original.or_else(|| args.and_then(|a| a.values.first())),
            ..Self::default()
        };
        for candidate in site.targets() {
            let KnownCallTargetRef::ModuleExport { specifier, .. } = candidate.target else {
                continue;
            };
            match specifier {
                "fast-glob" | "globby" | "tinyglobby" => {
                    if specifier == "tinyglobby" {
                        let cwd = super::super::owned::path_provenance(ts)
                            .and_then(|p| p.arg_member_paths.get(&site.offset))
                            .and_then(|args| {
                                args.iter().find(|(i, key, _)| *i == 1 && key == "cwd")
                            })
                            .map(|(_, _, path)| path);
                        policy.tiny = Some(tiny::Crawl::new(pattern, options, cwd));
                    }
                    if specifier != "tinyglobby" {
                        policy.fast = fast::Fast::new(
                            options,
                            specifier == "globby",
                            enabled("baseNameMatch", false),
                        );
                    }
                    policy.follows |= enabled("followSymbolicLinks", true);
                    policy.basename |= specifier != "tinyglobby" && enabled("baseNameMatch", false);
                    policy.expands |=
                        specifier != "fast-glob" && enabled("expandDirectories", true);
                }
                "glob" => {
                    policy.follows |= enabled("follow", false);
                    policy.basename |= enabled("matchBase", false);
                }
                "node:fs" | "fs" | "node:fs/promises" | "fs/promises" => {
                    policy.follows |= enabled("followSymlinks", false);
                }
                _ => {}
            }
        }
        policy
    }

    pub(super) fn version_dependent(&self) -> bool {
        self.fast.has_discovery()
    }

    pub(super) fn reaches(
        &self,
        root: &PathOrigin,
        scan: &PathOrigin,
        destinations: &[Vec<String>],
        modern: bool,
    ) -> bool {
        let mut prefix = Vec::new();
        if scan.anchor == PathAnchor::Temp {
            if scan.temp_sites != root.temp_sites {
                return false;
            }
        } else {
            prefix.extend_from_slice(&root.segments);
        }
        let offset = self
            .tiny
            .as_ref()
            .and_then(|crawl| crawl.frame.offset(scan))
            .or(scan.glob_cwd_len);
        let cwd = offset.unwrap_or_default().min(scan.segments.len());
        prefix.extend_from_slice(&scan.segments[..cwd]);
        let pattern = &scan.segments[cwd..];
        let fixed = pattern
            .iter()
            .take_while(|part| !part.contains(['*', '?']))
            .count();
        // A literal lookup (including ".") returns a path without listing it.
        // A missing parameter pattern, unlike a literal dot, can still recurse.
        let unknown = pattern.is_empty()
            && (scan.param.is_some() && scan.glob_cwd_len.is_none() || !scan.root_tails.is_empty());
        if let Some(crawl) = self.tiny.as_ref().filter(|_| !unknown) {
            return crawl.reaches(
                &prefix,
                pattern,
                destinations,
                self.follows,
                self.expands,
                offset.is_some(),
            );
        }
        if self
            .fast
            .discovers(&prefix, destinations, modern, self.follows)
        {
            return true;
        }
        let unfiltered = self.fast.bypass && fixed < pattern.len();
        let base = prefix.len();
        let basename = self.basename
            && (scan.anchor != PathAnchor::Temp || scan.glob_cwd_len.is_some())
            && pattern.len() == 1
            && self
                .original
                .is_none_or(|value| bare_pattern(value, &pattern[0]));
        if fixed == pattern.len() && !unknown && !self.expands && !basename {
            return false;
        }
        if !basename {
            prefix.extend_from_slice(&pattern[..fixed]);
        }
        let descends = unfiltered
            || unknown
            || basename
            || (self.expands && fixed == pattern.len())
            || fixed + 1 < pattern.len()
            || pattern.last().is_some_and(|part| part == "**");
        destinations.iter().any(|dest| {
            prefix.starts_with(dest)
                || (self.follows
                    && descends
                    && dest.strip_prefix(prefix.as_slice()).is_some_and(|tail| {
                        let relative = offset.map(|_| &dest[base..]);
                        self.fast.allows(tail, relative)
                            && (unfiltered
                                || basename
                                || unknown
                                || scan.dynamic
                                || scan.inexact_components
                                || may_descend(&pattern[fixed..], tail, self.expands))
                    }))
        })
    }
}

// Basename rewriting is decided on the original pattern, before "./" disappears.
fn bare_pattern(value: &ArgumentValue, name: &str) -> bool {
    match value {
        ArgumentValue::Scalar(serde_json::Value::String(pattern)) => pattern == name,
        ArgumentValue::Array(values) => values.iter().any(|item| bare_pattern(item, name)),
        _ => true,
    }
}
