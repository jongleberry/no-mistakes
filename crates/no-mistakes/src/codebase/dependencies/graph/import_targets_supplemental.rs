use super::super::{import_edge_bit, DepGraph, EdgeKind, ImportTarget, ORDERED_IMPORT_EDGES};
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SupplementalImportKind {
    ExternalNodeModule,
    UnresolvedRelative,
}

fn is_relative_module_specifier(specifier: &str) -> bool {
    let path_part = specifier.split(['?', '#']).next().unwrap_or(specifier);
    path_part == "."
        || path_part == ".."
        || path_part.starts_with("./")
        || path_part.starts_with("../")
}

impl DepGraph {
    /// File targets visible through the aggregate specifier lookup, independent
    /// of whether a particular import kind contributes a dependency edge.
    pub(crate) fn aggregate_import_files(&self, importer: &Path) -> impl Iterator<Item = &Path> {
        self.import_targets
            .get(importer)
            .into_iter()
            .flat_map(|targets| {
                targets.records.values().filter_map(|records| {
                    match &records.aggregate.as_ref()?.target {
                        ImportTarget::File(path) => Some(path.as_path()),
                        _ => None,
                    }
                })
            })
    }

    pub(crate) fn supplemental_import_targets<'a>(
        &'a self,
        importer: &Path,
        allowed: Option<&HashSet<EdgeKind>>,
    ) -> Vec<(SupplementalImportKind, &'a str, Vec<EdgeKind>)> {
        let Some(targets) = self.import_targets.get(importer) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (specifier, spec_targets) in &targets.records {
            let (kind, expected_target) = if specifier.starts_with("node:") {
                (
                    SupplementalImportKind::ExternalNodeModule,
                    ImportTarget::External,
                )
            } else if is_relative_module_specifier(specifier) {
                (
                    SupplementalImportKind::UnresolvedRelative,
                    ImportTarget::Unresolved,
                )
            } else {
                continue;
            };
            let mut mask = 0u8;
            for record in spec_targets.by_kind.values() {
                if record.target == expected_target {
                    mask |= record.graph_edges;
                }
            }
            if mask == 0 {
                continue;
            }
            let edges: Vec<EdgeKind> = ORDERED_IMPORT_EDGES
                .into_iter()
                .filter(|edge| {
                    (mask & import_edge_bit(*edge)) != 0
                        && allowed.is_none_or(|set| set.contains(edge))
                })
                .collect();
            if !edges.is_empty() {
                out.push((kind, specifier.as_str(), edges));
            }
        }
        out.sort_unstable_by(|a, b| a.1.cmp(b.1));
        out
    }
}
