use super::SharedWorkspace;
use no_mistakes::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

pub(super) fn prepare(
    root: &Path,
    tsconfig_path: Option<&Path>,
    tsconfig: &TsConfig,
    config: &NoMistakesConfig,
    snapshot: &no_mistakes::codebase::ts_source::VisiblePathSnapshot,
    sources: &SourceStore,
    workspace: &SharedWorkspace,
) -> Arc<TsConfigCatalog> {
    let catalog = if let Some(path) = tsconfig_path {
        let path = no_mistakes::config::resolve(root, path);
        TsConfigCatalog::forced(
            root,
            tsconfig.clone(),
            Some(no_mistakes::codebase::ts_resolver::normalize_path(&path)),
        )
    } else if !super::consumers::needs_tsconfig_catalog(config, workspace.deadlines) {
        TsConfigCatalog::forced(root, tsconfig.clone(), None)
    } else {
        let mut root_paths = snapshot.paths_for(root);
        let mut candidate_roots = vec![root.to_path_buf()];
        candidate_roots.extend(
            no_mistakes::integration_tests::configured_runner_config_dirs_from_visible(
                root,
                config,
                &root_paths,
            ),
        );
        candidate_roots.extend(
            no_mistakes::codebase::rules::require_storybook_stories::configured_project_roots(
                root, config,
            ),
        );
        candidate_roots.extend(
            no_mistakes::codebase::rules::nextjs_redirect_destinations::configured_project_roots(
                root, config,
            ),
        );
        // Discovery also retains explicitly included projects outside the root.
        // Seed their primary configs before resolving nested manifest spreads.
        for project in
            no_mistakes::codebase::rules::postgres_sql_statement_policy::manifest_project_roots(
                root, config,
            )
        {
            if !project.starts_with(root) {
                Arc::make_mut(&mut root_paths).extend(snapshot.paths_for(&project).iter().cloned());
            }
            candidate_roots.push(project);
        }
        TsConfigCatalog::from_visible_and_sources_with_workspace(
            root,
            &candidate_roots,
            &root_paths,
            sources,
            workspace
                .map
                .as_ref()
                .expect("automatic tsconfig catalog requires a workspace projection"),
        )
    };
    Arc::new(catalog)
}
