//! Cargo-specific uncertainty that depends on other packages' parsed facts.
use super::super::{syntax::macros::conditions::Kind, RustTestFacts, WorkspaceDepGraph};
use super::ParsedFile;
use crate::codebase::ts_source::SourceStore;
use crate::fx::PathSet;

impl RustTestFacts {
    pub(in super::super) fn check_dispatch(
        &mut self,
        files: &mut [ParsedFile<'_>],
        graph: &WorkspaceDepGraph,
        sources: &SourceStore,
    ) {
        // A standard write expands to a receiver call. Without type information
        // we cannot exclude a local implementation or one in a dependency.
        let mut writers = PathSet::default();
        let mut formatters = PathSet::default();
        for (_, owner, parsed) in files.iter() {
            let Some(source) = parsed else { continue };
            if source.formatting.formatter && !formatters.contains(*owner) {
                formatters.extend(graph.transitive_dependents(owner));
            }
            if source.formatting.writer && !writers.contains(*owner) {
                writers.extend(graph.transitive_dependents(owner));
            }
        }
        let mut aliases = crate::fx::fx_map();
        for (dependency, consumers) in &graph.reverse_deps {
            let Some(meta) = graph.packages.get(dependency) else {
                continue;
            };
            if super::syntax::macros::ROOTS.contains(&meta.library_name.as_str()) {
                for consumer in consumers {
                    aliases
                        .entry(consumer.as_path())
                        .or_insert_with(Vec::new)
                        .push(&meta.library_name);
                }
            }
        }
        for (file, owner, parsed) in files {
            let Some(source) = parsed else { continue };
            let shadow = aliases
                .get(*owner)
                .into_iter()
                .flatten()
                .filter_map(|name| source.macro_names.get(*name))
                .copied()
                .min();
            let reachable = |set: &PathSet| {
                set.contains(*owner) || (graph.dependency_overrides && !set.is_empty())
            };
            let write = source.formatting.write_line.filter(|_| reachable(&writers));
            let format = source
                .formatting
                .format_line
                .filter(|_| reachable(&formatters));
            if let Some(line) = shadow.into_iter().chain(write).chain(format).min() {
                source.unjudgeable_test_macro = true;
                source.unresolved_fixture_read = true;
                source.why.note(Kind::UnjudgeableMacro, Some(line));
                self.target_owners.record(file, Some(source), sources);
            }
        }
    }
}
