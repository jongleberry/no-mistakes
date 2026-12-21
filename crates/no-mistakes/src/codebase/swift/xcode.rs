mod pbxproj;
mod pbxproj_groups;
mod pbxproj_targets;
mod resolve;
mod test_plan;
mod types;
mod workspace;

use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use no_mistakes_invocation::RepoPath;
use resolve::{
    apply_test_plans, attach_cross_project_deps, normalize_test_plan_name, resolve_container,
    resolve_scheme,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) use types::{SwiftXcodeDiagnostic, SwiftXcodeOrigin};

pub(crate) struct XcodeCollectionResult {
    pub packages: Vec<SwiftPackageFacts>,
    pub extra_swift_packages: Vec<PathBuf>,
    pub diagnostics: Vec<SwiftXcodeDiagnostic>,
}

pub(crate) fn is_xcode_manifest_path(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name == "project.pbxproj"
        || name == "contents.xcworkspacedata"
        || path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("xctestplan"))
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
        let scheme = resolve_scheme(&project_path, container, all_files, &mut diagnostics);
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
        let scheme = resolve_scheme(&workspace_path, container, all_files, &mut diagnostics);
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

    let mut test_plans = Vec::new();
    let mut seen_plan_paths = BTreeSet::new();
    for raw_plan in &xcode.test_plans {
        let plan_path = normalize_path(&RepoPath::resolve_os_path(root, raw_plan));
        if seen_plan_paths.insert(plan_path.clone()) {
            if let Some(parsed) = test_plan::parse_test_plan(&plan_path, sources, &mut diagnostics)
            {
                test_plans.push(parsed);
            }
        }
    }

    let mut packages: Vec<SwiftPackageFacts> = Vec::new();
    let mut seen_projects: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let mut cross_deps: Vec<(usize, String, PathBuf, String)> = Vec::new();

    for (project_path, meta) in project_bindings {
        if let Some(&idx) = seen_projects.get(&project_path) {
            if meta.is_workspace {
                if let Some(origin) = packages[idx].xcode.as_mut() {
                    origin.container_path = meta.container_path;
                    origin.is_workspace = true;
                    if meta.scheme.is_some() {
                        origin.scheme = meta.scheme;
                    }
                    if let Some(plan) = meta.test_plan.as_deref() {
                        origin.test_plan = Some(normalize_test_plan_name(plan));
                    }
                }
                packages[idx].manifest_paths.extend(meta.extra_manifests);
            }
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
        let origin = SwiftXcodeOrigin {
            container_path: meta.container_path,
            is_workspace: meta.is_workspace,
            project_path: parsed.project_path.clone(),
            scheme: meta.scheme,
            test_plan: meta.test_plan.as_deref().map(normalize_test_plan_name),
            ..Default::default()
        };
        packages.push(SwiftPackageFacts {
            package_root: parsed.project_root,
            manifest_paths,
            local_package_paths: parsed.local_package_paths,
            local_package_bindings: parsed.local_package_bindings,
            products: BTreeMap::new(),
            targets: parsed.targets,
            xcode: Some(origin),
        });
    }

    for package in &mut packages {
        if let Some(origin) = package.xcode.as_mut() {
            apply_test_plans(
                origin,
                &mut package.manifest_paths,
                &test_plans,
                &mut diagnostics,
            );
        }
        package.manifest_paths.sort();
        package.manifest_paths.dedup();
    }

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

struct XcodeContainerMeta {
    container_path: PathBuf,
    is_workspace: bool,
    scheme: Option<String>,
    test_plan: Option<String>,
    extra_manifests: Vec<PathBuf>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod edge_cases_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod review_fixes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
