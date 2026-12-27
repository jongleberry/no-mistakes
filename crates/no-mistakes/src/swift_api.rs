//! Library entrypoint for the `swift` command and its N-API parity bindings.
//!
//! Re-exposes the already-integrated Swift graph facts as two queries:
//! `importers` (reverse `SwiftImport`/`SwiftReference` traversal) and
//! `test-targets` (reverse traversal restricted to SwiftPM or Xcode test targets).

use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
use crate::codebase::swift::collect_swift_facts_with_config;
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::config::v2::load_v2_config_from_source_store;
use crate::config::v2::schema::SwiftConfig;

mod command;
mod targets;
mod types;
use command::{test_command, xcodebuild_test_command};
use targets::{build_target_index, record_test_targets, TargetInfo, XcodeCommandMeta};
pub(crate) use types::collect_warnings;
pub use types::{
    ImporterRow, SwiftImportersReport, SwiftTestTargetsReport, SwiftWarning, TestTargetRow,
};

/// A built Swift graph plus the file→target index used to answer queries.
pub struct SwiftReport {
    root: PathBuf,
    graph: DepGraph,
    targets: HashMap<PathBuf, Vec<TargetInfo>>,
    /// Cloned `tests.swift.baseCommands`. Omitted SwiftPM packages use `swift test`
    /// and omitted Xcode containers use `xcodebuild test`.
    base_commands: BTreeMap<String, Vec<String>>,
    warnings: Vec<SwiftWarning>,
}

/// Build the Swift graph and target index once.
pub fn analyze_project(root: &Path, config_path: Option<&Path>) -> Result<SwiftReport> {
    crate::invocation::check_timeout()?;
    let root = normalize_path(root);
    let visible_paths = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let root_visible_paths = visible_paths.paths_for(&root);
    // Propagate errors so an explicit but missing/invalid `--config` is reported
    // instead of silently producing an empty result.
    let sources = visible_paths.source_store_for(&root);
    let config =
        load_v2_config_from_source_store(&root, config_path, &root_visible_paths, &sources)?;
    let packages = config.tests.swift.packages.clone();

    let tsconfig = TsConfig::default();
    let plan = GraphBuildPlan {
        swift: true,
        ..GraphBuildPlan::default()
    };
    let graph_files = crate::codebase::dependencies::graph::GraphFiles::from_files(
        crate::codebase::ts_source::discover_files_from_visible(&root, &[], &root_visible_paths),
    );
    let codebase_config =
        crate::codebase::config::config_from_loaded_v2(&root, config_path, &config);
    let prepared_graph = crate::codebase::dependencies::graph::prepare_graph_config(
        &root,
        plan,
        &codebase_config,
        &config,
        &visible_paths,
    )?;
    let facts = collect_swift_facts_with_config(
        &root,
        graph_files.all(),
        &packages,
        config.tests.swift.toolchain_version.as_deref(),
        &config.tests.swift.xcode,
        Some(&sources),
    );
    crate::invocation::check_timeout()?;
    let graph = DepGraph::build_with_plan_files_prepared_config_and_swift_facts(
        &root,
        &tsconfig,
        plan,
        &graph_files,
        config_path,
        &prepared_graph,
        &facts,
    )?;
    crate::invocation::check_timeout()?;
    let targets = build_target_index(&facts)?;
    let warnings = collect_warnings(&root, &facts);

    crate::invocation::check_timeout()?;
    Ok(SwiftReport {
        root,
        graph,
        targets,
        base_commands: config.tests.swift.base_commands,
        warnings,
    })
}

impl SwiftReport {
    /// Reject a query path that does not exist and is not known to Git.
    pub fn validate_query_file(&self, file: &str) -> Result<()> {
        let path = normalize_path(&self.root.join(file));
        let unknown =
            crate::codebase::missing_paths::unknown_paths(&self.root, [path.clone()], None)?;
        if unknown.contains(&path) {
            return Err(crate::codebase::missing_paths::not_a_file(Path::new(file)));
        }
        Ok(())
    }

    /// Non-fatal diagnostics recorded while loading configured Swift/Xcode inputs.
    pub fn warnings(&self) -> &[SwiftWarning] {
        &self.warnings
    }

    /// Swift files that import or reference the given file, paired with any warnings.
    pub fn importers_report(&self, file: &str) -> SwiftImportersReport {
        SwiftImportersReport {
            importers: self.importers(file),
            warnings: self.warnings.clone(),
        }
    }

    /// SwiftPM and Xcode test targets that transitively cover the given file, paired with any warnings.
    pub fn test_targets_report(&self, file: &str) -> SwiftTestTargetsReport {
        SwiftTestTargetsReport {
            test_targets: self.test_targets(file),
            warnings: self.warnings.clone(),
        }
    }
    /// Swift files that import or reference the given file (direct + transitive).
    pub fn importers(&self, file: &str) -> Vec<ImporterRow> {
        let node = NodeId::file(normalize_path(&self.root.join(file)));
        let allowed: HashSet<EdgeKind> = [EdgeKind::SwiftImport, EdgeKind::SwiftReference].into();
        let mut rows: Vec<ImporterRow> = self
            .graph
            .dependents_of(&[node], None, Some(&allowed))
            .into_iter()
            .filter_map(|entry| {
                entry.node.as_file().map(|path| ImporterRow {
                    file: self.rel(path),
                    depth: entry.depth,
                })
            })
            .collect();
        rows.sort();
        rows.dedup();
        rows
    }

    /// SwiftPM and Xcode test targets that transitively cover the given file.
    pub fn test_targets(&self, file: &str) -> Vec<TestTargetRow> {
        let path = normalize_path(&self.root.join(file));
        let allowed: HashSet<EdgeKind> = [
            EdgeKind::SwiftImport,
            EdgeKind::SwiftReference,
            EdgeKind::SwiftPackageDependency,
        ]
        .into();
        let mut seen: BTreeSet<(String, String, Option<XcodeCommandMeta>)> = BTreeSet::new();
        // The queried file's own test target covers it, but `dependents_of` does
        // not return the root node, so seed it explicitly.
        record_test_targets(&self.root, &self.targets, &path, &mut seen);
        let node = NodeId::file(path);
        let entries = self.graph.dependents_of(&[node], None, Some(&allowed));
        for path in entries.iter().filter_map(|entry| entry.node.as_file()) {
            record_test_targets(&self.root, &self.targets, path, &mut seen);
        }
        seen.into_iter()
            .map(|(target, package, xcode)| {
                let base = SwiftConfig::base_command_in(&self.base_commands, &package);
                let command = match xcode {
                    Some(meta) => xcodebuild_test_command(
                        &package,
                        meta.workspace,
                        meta.scheme.as_deref(),
                        meta.test_plan.as_deref(),
                        &target,
                        base,
                    ),
                    None => test_command(&package, &target, base),
                };
                TestTargetRow {
                    command,
                    target,
                    package,
                }
            })
            .collect()
    }

    fn rel(&self, path: &Path) -> String {
        crate::codebase::ts_source::relative_slash_path(&self.root, path)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
