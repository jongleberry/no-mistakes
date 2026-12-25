//! Links package products to the local packages of a workspace. A project that
//! uses a package of its workspace stores only the product name, so the package
//! is found the way Xcode finds it: among all local packages the workspace loads.
use super::types::SwiftXcodeDiagnostic;
use super::workspace::ParsedWorkspace;
use crate::codebase::relative_path::relative_path_between;
use crate::codebase::swift::SwiftPackageFacts;
use std::path::{Path, PathBuf};

mod scope;
use scope::{candidates, packages_in_scope, problem};

struct ProductLink {
    target: String,
    product: String,
    packages: Vec<PathBuf>,
    by_name: bool,
}

/// SwiftPM identifies a local package by the name of its folder.
pub(super) fn package_identity(package_root: &Path) -> String {
    package_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(in crate::codebase::swift) fn link_workspace_packages(
    packages: &mut [SwiftPackageFacts],
    workspaces: &[ParsedWorkspace],
) -> Vec<SwiftXcodeDiagnostic> {
    let mut diagnostics = Vec::new();
    // Every scope is read before the first link changes a project.
    let mut links = Vec::new();
    for (index, project) in packages.iter().enumerate() {
        if project.xcode.is_some() {
            for link in product_links(packages, project, workspaces, &mut diagnostics) {
                links.push((index, link));
            }
        }
    }
    for (index, link) in links {
        apply_link(&mut packages[index], link);
    }
    diagnostics
}

fn product_links(
    packages: &[SwiftPackageFacts],
    project: &SwiftPackageFacts,
    workspaces: &[ParsedWorkspace],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Vec<ProductLink> {
    let scope = packages_in_scope(packages, project, workspaces);
    let mut links = Vec::new();
    for target in project.targets.values() {
        for product in &target.dependencies {
            let by_name = !target.product_packages.contains_key(product);
            // A target of the project, such as a script target for `SwiftLint`.
            let is_target = target.local_dependencies.contains(product)
                || project.targets.contains_key(product);
            if by_name && is_target {
                continue;
            }
            let found = candidates(project, target, product, &scope);
            if let Some(problem) = problem(target, product, found.as_deref(), &scope) {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: project.manifest_paths[0].clone(),
                    message: format!(
                        "Package product `{product}` of target `{}` {problem}",
                        target.name
                    ),
                });
            }
            links.extend(found.map(|packages| ProductLink {
                target: target.name.clone(),
                product: product.clone(),
                packages,
                by_name,
            }));
        }
    }
    links
}

fn apply_link(project: &mut SwiftPackageFacts, link: ProductLink) {
    for root in &link.packages {
        let rel = relative_path_between(&project.package_root, root);
        let identity = package_identity(root);
        if link.by_name && link.packages.len() == 1 {
            if let Some(target) = project.targets.get_mut(&link.target) {
                target
                    .product_packages
                    .insert(link.product.clone(), identity.clone());
            }
        }
        if project
            .local_package_bindings
            .insert(rel.clone(), identity)
            .is_none()
        {
            project.local_package_paths.push(rel);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
