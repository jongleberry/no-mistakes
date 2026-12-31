use super::helpers::{lockfile_packages, resolve_args};
use super::revisions::RevisionSources;
use super::{
    Arc, AtomicUsize, GraphInputs, HashMap, JsonAssetChanges, Mutex, OnceLock, Path, PathBuf,
    PlanArgs, PreparedDependencies, PreparedTestPlanInputs, PreparedTestPlanRequest, Result,
    VisiblePathSnapshot,
};
use crate::changed_files::{collect_changed_files, existing_changed_files};
use crate::dotnet_dependency_changes::analyze_dotnet_dependency_changes;
use crate::lockfile_changes::analyze_lockfile_changes;
use crate::package_manifest_changes::analyze_package_manifest_changes;
use crate::swift_manifest_changes::analyze_swift_manifest_changes;
use crate::swift_resolved_changes::analyze_swift_resolved_changes;
use anyhow::Context;
impl PreparedTestPlanInputs {
    pub fn prepare(args: &PlanArgs) -> Result<Self> {
        no_mistakes_core::perf_trace::trace("tests_plan.inventory", || {
            let args = resolve_args(args)?;
            let cwd = std::env::current_dir().context("cwd must be accessible")?;
            let root = no_mistakes_core::cli::resolve_optional_root(Some(&args.root), &cwd);
            let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
            let root = root.canonicalize().unwrap_or(root);
            let visible_paths = Arc::new(VisiblePathSnapshot::new_observed(
                &root,
                no_mistakes_core::diagnostics::current(),
            ));
            let root_visible_paths = visible_paths.paths_for(&root);
            let config_path = no_mistakes_core::config::v2::effective_v2_config_path_from_visible(
                &root,
                args.config.as_deref(),
                &root_visible_paths,
            )?;
            let sources = visible_paths.source_store_for(&root);
            let config = no_mistakes_core::config::v2::load_v2_config_from_source_store(
                &root,
                args.config.as_deref(),
                &root_visible_paths,
                &sources,
            )?;
            let mut collected = collect_changed_files(&args, &root)?;
            let mut changes_input = crate::plan::changes::ChangesInput::load_from_parts(
                &args, &root, &config, &sources,
            );
            if let Some(input) = &mut changes_input {
                if let Ok(report) = &input.report {
                    for path in &report.changed_files {
                        if let Err(error) = collected.push_manual_path(Path::new(path), &root) {
                            input.report = Err(format!(
                                "Invalid changedFiles entry `{path}` in changes report: {error}"
                            ));
                            break;
                        }
                    }
                }
            }
            Ok(Self {
                graph_plan: super::plan_inputs_guard::plan_graph_build_plan(&args, &config),
                args,
                root,
                visible_paths,
                root_visible_paths,
                config,
                config_path,
                collected,
                changes_input,
            })
        })
    }
    pub fn root_visible_paths(&self) -> &[PathBuf] {
        &self.root_visible_paths
    }
    pub fn finish(mut self) -> Result<PreparedTestPlanRequest> {
        let sources = self.visible_paths.source_store_for(&self.root);
        let mut changed_files = existing_changed_files(&self.collected);
        let linked_targets = self.expand_links_for(&sources, &mut changed_files);
        let deps =
            no_mistakes_core::perf_trace::trace("tests_plan.dependencies", || -> Result<_> {
                let Self {
                    args,
                    root,
                    root_visible_paths,
                    config,
                    collected,
                    ..
                } = &self;
                let tsconfig = super::plan_inputs_guard::resolve_plan_tsconfig(
                    args,
                    root,
                    root_visible_paths,
                )?;
                // This plan owns its source store. Cargo needs module and test links,
                // but only reference queries consume the per-item Rust use index.
                sources.declare_no_rust_item_queries();
                let revisions = RevisionSources::prepare(root, args, Arc::clone(&sources));
                let json_assets = JsonAssetChanges::prepare(
                    args,
                    root,
                    &config.test_plan.json_assets,
                    collected,
                    &sources,
                    &revisions,
                );
                let workspace_map =
                    no_mistakes_core::codebase::workspaces::load_from_source_store(root, &sources)
                        .unwrap_or_default();
                let package_manifest_analysis = analyze_package_manifest_changes(
                    root,
                    &collected.files,
                    &revisions,
                    &workspace_map,
                    &sources,
                );
                let lockfile_analysis =
                    analyze_lockfile_changes(root, &collected.files, &revisions);
                let swift_resolved_analysis =
                    analyze_swift_resolved_changes(root, config, &collected.files, &revisions);
                let swift_manifest_analysis =
                    analyze_swift_manifest_changes(root, config, &collected.files, &revisions);
                let dotnet_dependency_analysis =
                    analyze_dotnet_dependency_changes(root, &collected.files, &revisions);
                let lockfile_changed_packages =
                    lockfile_packages(root, &lockfile_analysis, &package_manifest_analysis);
                Ok(PreparedDependencies {
                    tsconfig,
                    sources,
                    revisions,
                    changed_files,
                    json_assets,
                    workspace_map,
                    package_manifest_analysis,
                    lockfile_analysis,
                    swift_resolved_analysis,
                    swift_manifest_analysis,
                    dotnet_dependency_analysis,
                    lockfile_changed_packages,
                })
            })?;
        let GraphInputs {
            tsconfig_catalog,
            discovery_files,
            excluded_configs,
            resource_candidates,
            seed_inventory,
            graph_plan,
            mut prepared_graph_config,
            prepared_test_projects,
            test_filter,
        } = self.prepare_graph(
            &deps.tsconfig,
            &deps.sources,
            &deps.workspace_map,
            &deps.json_assets,
        )?;
        prepared_graph_config.enable_lock_imports(
            deps.lockfile_analysis
                .diff_by_lockfile
                .iter()
                .map(|(path, _)| path.as_path()),
        );
        deps.sources.report_python_import_gaps();
        Ok(PreparedTestPlanRequest {
            output: Default::default(),
            args: self.args,
            root: self.root,
            visible_paths: self.visible_paths,
            sources: deps.sources,
            revisions: deps.revisions,
            root_visible_paths: self.root_visible_paths,
            config: self.config,
            config_path: self.config_path,
            tsconfig: deps.tsconfig,
            tsconfig_catalog,
            collected: self.collected,
            changed_files: deps.changed_files,
            linked_targets,
            json_assets: deps.json_assets,
            package_manifest_analysis: deps.package_manifest_analysis,
            lockfile_analysis: deps.lockfile_analysis,
            swift_resolved_analysis: deps.swift_resolved_analysis,
            swift_manifest_analysis: deps.swift_manifest_analysis,
            dotnet_dependency_analysis: deps.dotnet_dependency_analysis,
            lockfile_changed_packages: deps.lockfile_changed_packages,
            workspace_map: deps.workspace_map,
            discovery_files,
            excluded_configs,
            resource_candidates,
            seed_inventory,
            graph_plan,
            prepared_graph_config,
            prepared_test_projects,
            ignored_test_projects: OnceLock::new(),
            test_filter,
            graph: OnceLock::new(),
            discovered_tests: Mutex::new(HashMap::new()),
            changes_input: self.changes_input,
            config_invalidation: OnceLock::new(),
            #[cfg(any(test, feature = "test-support"))]
            cargo_view_builds: AtomicUsize::new(0),
            graph_builds: AtomicUsize::new(0),
            framework_discoveries: AtomicUsize::new(0),
        })
    }
}
