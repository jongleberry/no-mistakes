mod pbxproj;
mod pbxproj_groups;
mod pbxproj_sync;
mod pbxproj_targets;
mod resolve;
mod resolve_plans;
mod resolve_plans_apply;
mod resolve_schemes;
mod test_plan;
mod test_plan_filter;
mod test_plan_match;
mod test_plan_validate;
mod types;
mod workspace;

use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use no_mistakes_invocation::RepoPath;
use resolve::{
    attach_cross_project_deps, binding_from_meta, resolve_container, resolve_scheme,
    warn_unconfigured_scheme_test_plans, XcodeContainerMeta,
};
use resolve_plans::{apply_all_test_plans, PlanApplyCtx};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) use resolve::{is_xcode_manifest_path, normalize_test_plan_name};
pub(crate) use test_plan_match::{
    evaluate_file_against_binding, XcodeFileTestPlanMatch, XcodeTestSelector,
};
pub(crate) use test_plan_validate::validate_target_filters;
pub(crate) use types::{SwiftXcodeDiagnostic, SwiftXcodeOrigin};

pub(crate) struct XcodeCollectionResult {
    pub packages: Vec<SwiftPackageFacts>,
    pub extra_swift_packages: Vec<PathBuf>,
    pub diagnostics: Vec<SwiftXcodeDiagnostic>,
}

pub(crate) fn collect_xcode_packages(
    root: &Path,
    all_files: &[PathBuf],
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
) -> XcodeCollectionResult {
    let mut diagnostics = Vec::new();
    let mut extra_swift_packages = Vec::new();
    let mut project_bindings: Vec<(PathBuf, XcodeContainerMeta)> = Vec::new();
    for container in &xcode.projects {
        let project_path = resolve_container(root, container);
        let scheme = resolve_scheme(&project_path, &[], container, all_files, &mut diagnostics);
        project_bindings.push((
            project_path.clone(),
            XcodeContainerMeta {
                container_path: project_path,
                is_workspace: false,
                scheme,
                test_plan: container.test_plan.clone(),
                extra_manifests: Vec::new(),
            },
        ));
    }
    for container in &xcode.workspaces {
        let workspace_path = resolve_container(root, container);
        let Some(ws) =
            workspace::parse_workspace(&workspace_path, all_files, sources, &mut diagnostics)
        else {
            continue;
        };
        let scheme = resolve_scheme(
            &workspace_path,
            &ws.xcode_projects,
            container,
            all_files,
            &mut diagnostics,
        );
        extra_swift_packages.extend(ws.swift_packages);
        for proj in ws.xcode_projects {
            project_bindings.push((
                proj,
                XcodeContainerMeta {
                    container_path: workspace_path.clone(),
                    is_workspace: true,
                    scheme: scheme.clone(),
                    test_plan: container.test_plan.clone(),
                    extra_manifests: vec![ws.data_path.clone()],
                },
            ));
        }
    }

    let mut configured_plans = Vec::new();
    let mut parsed_by_path = BTreeMap::new();
    for raw_plan in &xcode.test_plans {
        let plan_path = normalize_path(&RepoPath::resolve_os_path(root, raw_plan));
        if parsed_by_path.contains_key(&plan_path) {
            continue;
        }
        let parsed = test_plan::parse_test_plan(&plan_path, sources, &mut diagnostics);
        if let Some(plan) = parsed.clone() {
            configured_plans.push(plan);
        }
        parsed_by_path.insert(plan_path, parsed);
    }

    let mut packages: Vec<SwiftPackageFacts> = Vec::new();
    let mut seen_projects: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let mut cross_deps: Vec<(usize, String, PathBuf, String)> = Vec::new();

    for (project_path, meta) in project_bindings {
        let binding = binding_from_meta(&meta);
        if let Some(&idx) = seen_projects.get(&project_path) {
            if let Some(origin) = packages[idx].xcode.as_mut() {
                origin.upsert_binding(binding);
            }
            packages[idx].manifest_paths.extend(meta.extra_manifests);
            continue;
        }
        let Some(parsed) =
            pbxproj::parse_pbxproj(&project_path, all_files, sources, &mut diagnostics)
        else {
            continue;
        };
        let idx = packages.len();
        seen_projects.insert(project_path.clone(), idx);
        for (src_target, dep_proj, dep_target) in parsed.cross_project_deps {
            cross_deps.push((idx, src_target, dep_proj, dep_target));
        }
        for rel_pkg in &parsed.local_package_paths {
            extra_swift_packages.push(normalize_path(&RepoPath::resolve_os_path(
                &parsed.project_root,
                rel_pkg,
            )));
        }
        let mut manifest_paths = vec![parsed.pbxproj_path];
        manifest_paths.extend(meta.extra_manifests);
        packages.push(SwiftPackageFacts {
            package_root: parsed.project_root,
            manifest_paths,
            local_package_paths: parsed.local_package_paths,
            local_package_bindings: parsed.local_package_bindings,
            products: BTreeMap::new(),
            targets: parsed.targets,
            xcode: Some(SwiftXcodeOrigin {
                project_path: parsed.project_path,
                bindings: vec![binding],
            }),
        });
    }

    apply_all_test_plans(
        &mut packages,
        &mut PlanApplyCtx {
            root,
            configured_plans: &configured_plans,
            parsed_by_path: &mut parsed_by_path,
            sources,
            diagnostics: &mut diagnostics,
        },
    );
    warn_unconfigured_scheme_test_plans(&packages, all_files, sources, &mut diagnostics);
    attach_cross_project_deps(&mut packages, &seen_projects, cross_deps);

    diagnostics.sort();
    diagnostics.dedup();
    extra_swift_packages.sort();
    extra_swift_packages.dedup();
    XcodeCollectionResult {
        packages,
        extra_swift_packages,
        diagnostics,
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod bindings_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod duplicate_container_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod edge_cases_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod malformed_scheme_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod plan_guards_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod plan_no_container_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod plan_resolution_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod plan_test_filters_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod review_fixes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod sync_and_schemes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod workspace_inferred_plan_tests;
