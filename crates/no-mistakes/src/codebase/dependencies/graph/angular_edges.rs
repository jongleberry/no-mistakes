//! `angular-file-replacement` edges and the build that declares each one.

use super::{Edge, EdgeKind, EdgeMap, GraphFiles, NodeId, PathInterner};
use crate::codebase::angular_workspace::{AngularWorkspace, BuildVariant, VariantReplacements};
use crate::fx::FxHashMap;
mod scope;
pub(crate) use scope::ReplacementScope;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why an edge exists: the entry of a build variant that replaces the original.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReplacementProvenance {
    /// The replaced file the importer names.
    pub original: PathBuf,
    /// The `replace` value as declared in the manifest.
    pub declared: String,
    pub variant: BuildVariant,
}

/// Angular workspace facts kept with the graph. Empty without Angular.
#[derive(Default)]
pub struct AngularGraphData {
    workspace: Arc<AngularWorkspace>,
    sets: Vec<VariantReplacements>,
    /// `(importer, replacement)` to every build that substitutes one for the other.
    edges: FxHashMap<(PathBuf, PathBuf), Vec<ReplacementProvenance>>,
    /// The `--configuration` of the test plan that owns this graph.
    configuration: Option<String>,
}

pub fn loads_module(kind: EdgeKind, target: &Path) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::WorkspaceImport
    ) || (kind == EdgeKind::AssetImport
        && target
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json")))
}

impl AngularGraphData {
    /// Keep the workspace and, when `emit` is set, derive one edge per importer
    /// of each replaced file. The original import edge is left as it is.
    /// Read the workspace from the request inventory and add its edges.
    pub(in crate::codebase::dependencies::graph) fn build(
        (root, files, sources): (&Path, &GraphFiles, &crate::codebase::ts_source::SourceStore),
        forward: &mut EdgeMap,
        interner: &PathInterner,
        emit: bool,
    ) -> Self {
        let paths = files.resource_candidates().iter().chain(files.all());
        let workspace = crate::codebase::angular_workspace::load(root, paths, sources);
        let (data, edges) = Self::collect(workspace, forward, interner, emit);
        super::merge_seeded_edges(forward, edges);
        data
    }

    fn collect(
        workspace: AngularWorkspace,
        forward: &EdgeMap,
        interner: &PathInterner,
        emit: bool,
    ) -> (Self, Vec<Edge>) {
        let sets = workspace.replacement_sets();
        let mut data = Self {
            workspace: Arc::new(workspace),
            sets,
            ..Self::default()
        };
        if !emit {
            return (data, Vec::new());
        }
        let mut replaced: FxHashMap<&Path, Vec<(&VariantReplacements, usize)>> =
            FxHashMap::default();
        for set in &data.sets {
            for (index, entry) in set.entries.iter().enumerate() {
                replaced
                    .entry(entry.replace.as_path())
                    .or_default()
                    .push((set, index));
            }
        }
        let mut found = BTreeSet::new();
        for (from, targets) in forward {
            let Some(importer) = from.as_file() else {
                continue;
            };
            for (to, kind) in targets {
                let Some(original) = to.as_file().filter(|path| loads_module(*kind, path)) else {
                    continue;
                };
                for (set, index) in replaced.get(original).into_iter().flatten() {
                    let entry = &set.entries[*index];
                    if entry.with != importer {
                        found.insert((
                            importer.to_path_buf(),
                            entry.with.clone(),
                            ReplacementProvenance {
                                original: entry.replace.clone(),
                                declared: entry.declared.clone(),
                                variant: set.variant.clone(),
                            },
                        ));
                    }
                }
            }
        }
        let mut edges = Vec::new();
        for (importer, replacement, provenance) in found {
            let key = (importer, replacement);
            if !data.edges.contains_key(&key) {
                edges.push((
                    NodeId::file_in(interner, &key.0),
                    NodeId::file_in(interner, &key.1),
                    EdgeKind::AngularFileReplacement,
                ));
            }
            data.edges.entry(key).or_default().push(provenance);
        }
        (data, edges)
    }

    pub(in crate::codebase::dependencies::graph) fn set_configuration(
        &mut self,
        configuration: Option<String>,
    ) {
        self.configuration = configuration;
    }

    pub fn configuration(&self) -> Option<&str> {
        self.configuration.as_deref()
    }

    pub fn workspace(&self) -> &AngularWorkspace {
        &self.workspace
    }

    pub fn sets(&self) -> &[VariantReplacements] {
        &self.sets
    }

    pub fn has_edges(&self) -> bool {
        !self.edges.is_empty()
    }

    pub fn provenance(&self, importer: &Path, replacement: &Path) -> &[ReplacementProvenance] {
        self.edges
            .get(&(importer.to_path_buf(), replacement.to_path_buf()))
            .map_or(&[], Vec::as_slice)
    }
}

impl AngularGraphData {
    /// Variants of edges whose importer (reverse) or replacement (forward) is
    /// in `reached`.
    pub(super) fn variants_touching(
        &self,
        reached: &crate::fx::PathSet,
        reverse: bool,
    ) -> Vec<BuildVariant> {
        let mut found = BTreeSet::new();
        for ((importer, replacement), provenance) in &self.edges {
            let tail = if reverse { importer } else { replacement };
            if reached.contains(tail) {
                found.extend(provenance.iter().map(|p| p.variant.clone()));
            }
        }
        found.into_iter().collect()
    }
}
