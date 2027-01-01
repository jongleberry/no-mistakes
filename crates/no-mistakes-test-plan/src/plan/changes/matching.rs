use super::{relative_path, PreparedTestPlanRequest};
use globset::{Glob, GlobSetBuilder};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::codebase::ts_source::FixtureReadIndex;
use rayon::prelude::*;
use regex::RegexSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct CategoryMatches<'a> {
    pub(super) tests: Vec<(&'a Path, Vec<&'a str>)>,
    pub(super) unmatched: Vec<&'a str>,
}

impl<'a> CategoryMatches<'a> {
    pub(super) fn find(
        prepared: &PreparedTestPlanRequest,
        discovered: &'a DiscoveredTests,
        name: &str,
        ids: &BTreeSet<&'a str>,
        attributes: Option<(&FixtureReadIndex, &BTreeMap<String, Vec<String>>)>,
    ) -> Result<Self, String> {
        let category = &prepared.config.changes.categories[name];
        let mut builder = GlobSetBuilder::new();
        for pattern in &category.tests {
            builder.add(
                Glob::new(pattern.trim_start_matches("./")).map_err(|error| {
                    format!("Invalid test glob in changes category `{name}`: {error}")
                })?,
            );
        }
        let tests = builder
            .build()
            .map_err(|error| format!("Invalid test globs in changes category `{name}`: {error}"))?;
        let template = category
            .match_pattern
            .as_deref()
            .unwrap_or("{id}")
            .replace("<id>", "{id}");
        if !template.contains("{id}") || ids.contains("") {
            return Err(format!(
                "Invalid ID or match pattern in changes category `{name}`"
            ));
        }
        let ids = ids.iter().copied().collect::<Vec<_>>();
        let literals: Vec<_> = ids.iter().map(|id| template.replace("{id}", id)).collect();
        let matcher = RegexSet::new(literals.iter().map(|literal| regex::escape(literal)))
            .map_err(|error| {
                format!("Cannot build ID matcher for changes category `{name}`: {error}")
            })?;
        let attributes = attributes
            .filter(|_| crate::plan::changes::attributes::loader_template(category).is_some());
        let allow_parse = !prepared.graph_is_initialized();
        let found: Vec<_> = discovered
            .tests
            .par_iter()
            .map(|path| (path, relative_path(&prepared.root, path)))
            .filter(|(_, rel)| tests.is_match(rel))
            .map(|(path, rel)| {
                prepared.source_store().read_path(path).map_or_else(
                    |_| {
                        Err(format!(
                            "Cannot read test `{rel}` for changes category `{name}`"
                        ))
                    },
                    |source| {
                        let indexes = matcher
                            .matches(&source)
                            .into_iter()
                            .map(|found| {
                                let selected = attributes.is_none_or(|(reads, paths)| {
                                    paths.get(ids[found]).is_none_or(|changed| {
                                        reads.affects(
                                            path,
                                            &source,
                                            &literals[found],
                                            changed,
                                            allow_parse,
                                        )
                                    })
                                });
                                (found, selected)
                            })
                            .collect::<Vec<_>>();
                        Ok((path.as_path(), indexes))
                    },
                )
            })
            .collect();
        let mut matched_ids = vec![false; ids.len()];
        let mut tests = Vec::new();
        for entry in found {
            let (path, indexes) = entry?;
            let mut selected = Vec::new();
            for (index, affects_test) in indexes {
                matched_ids[index] = true;
                if affects_test {
                    selected.push(ids[index]);
                }
            }
            if !selected.is_empty() {
                tests.push((path, selected));
            }
        }
        let unmatched = ids
            .into_iter()
            .zip(matched_ids)
            .filter_map(|(id, found)| (!found).then_some(id))
            .collect();
        Ok(Self { tests, unmatched })
    }
}
