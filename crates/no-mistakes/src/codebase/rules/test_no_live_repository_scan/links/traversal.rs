//! A fixed directory is opened directly. Following links discovered below it
//! depends on the glob provider, its options and the remaining pattern.
use super::super::enumerators::node_callback_glob;
#[path = "tiny.rs"]
mod tiny;
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};

#[derive(Default)]
pub(super) struct Traversal<'a> {
    original: Option<&'a ArgumentValue>,
    tiny: Option<tiny::Crawl>,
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

    pub(super) fn reaches(
        &self,
        root: &PathOrigin,
        scan: &PathOrigin,
        destinations: &[Vec<String>],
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
        let descends = unknown
            || basename
            || (self.expands && fixed == pattern.len())
            || fixed + 1 < pattern.len()
            || pattern.last().is_some_and(|part| part == "**");
        destinations.iter().any(|dest| {
            prefix.starts_with(dest)
                || (self.follows
                    && descends
                    && dest.strip_prefix(prefix.as_slice()).is_some_and(|tail| {
                        basename
                            || unknown
                            || scan.dynamic
                            || scan.inexact_components
                            || may_descend(&pattern[fixed..], tail, self.expands)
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

// A globstar can consume any number of directories. Only rule out a
// discovered link when a simple component before it cannot match.
fn may_descend(pattern: &[String], tail: &[String], expands: bool) -> bool {
    for (index, name) in tail.iter().enumerate() {
        let Some(part) = pattern.get(index) else {
            return expands;
        };
        if part == "**" || !part.is_ascii() || !name.is_ascii() || !PathOrigin::is_simple_glob(part)
        {
            return true;
        }
        if index + 1 == pattern.len() && !expands {
            return false;
        }
        let Ok(glob) = globset::GlobBuilder::new(part)
            .case_insensitive(true)
            .build()
        else {
            return true;
        };
        if !glob.compile_matcher().is_match(name) {
            return false;
        }
    }
    true
}
