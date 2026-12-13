//! A fixed directory is opened directly. Following links discovered below it
//! depends on the glob provider, its options and the remaining pattern.
use super::super::enumerators::node_callback_glob;
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};

#[derive(Default)]
pub(super) struct Traversal {
    follows: bool,
    basename: bool,
    expands: bool,
}

impl Traversal {
    pub(super) fn new(site: &ResolvedCallSite, ts: &TsFileFacts) -> Self {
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
        let mut policy = Self::default();
        for candidate in site.targets() {
            let KnownCallTargetRef::ModuleExport { specifier, .. } = candidate.target else {
                continue;
            };
            match specifier {
                "fast-glob" | "globby" | "tinyglobby" => {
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
            if scan.temp_offset != root.temp_offset {
                return false;
            }
        } else {
            prefix.extend_from_slice(&root.segments);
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
        // A literal lookup (including ".") returns a path without listing it.
        // A missing parameter pattern, unlike a literal dot, can still recurse.
        let unknown = pattern.is_empty()
            && (scan.param.is_some() && scan.glob_cwd_len.is_none() || !scan.root_tails.is_empty());
        let basename = self.basename && pattern.len() == 1;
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
            prefix.starts_with(dest) || (self.follows && descends && dest.starts_with(&prefix))
        })
    }
}
