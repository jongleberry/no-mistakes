//! Links package products to the local packages of a workspace. A project that
//! uses a package of its workspace stores only the product name, so the package
//! is found the way Xcode finds it: among all local packages the workspace loads.
use super::types::SwiftXcodeDiagnostic;
use super::workspace::ParsedWorkspace;
use crate::codebase::relative_path::relative_path_between;
use crate::codebase::swift::{SwiftPackageFacts, SwiftTargetFacts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
            let found = candidates(project, target, product, &scope);
            let problem = match found.as_deref() {
                None => continue,
                Some([]) if by_name && scope.values().any(|pkg| pkg.has_unread_products) => {
                    "is not in a local package that could be read. Write the product names and targets of each `Package.swift` as literals"
                }
                Some([_, _, ..]) => "is offered by more than one local package, so all of them are linked. Rename one of the products",
                Some(_) => "",
            };
            if !problem.is_empty() {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: project.manifest_paths[0].clone(),
                    message: format!(
                        "Package product `{product}` of target `{}` {problem}",
                        target.name
                    ),
                });
            }
            links.push(ProductLink {
                target: target.name.clone(),
                product: product.clone(),
                packages: found.unwrap_or_default(),
                by_name,
            });
        }
    }
    links
}

/// The packages that may offer `product`, or `None` when the project already
/// resolves it through a target or a package reference of its own.
fn candidates(
    project: &SwiftPackageFacts,
    target: &SwiftTargetFacts,
    product: &str,
    scope: &BTreeMap<PathBuf, &SwiftPackageFacts>,
) -> Option<Vec<PathBuf>> {
    let matching = |matches: &dyn Fn(&Path, &SwiftPackageFacts) -> bool| -> Vec<PathBuf> {
        scope
            .iter()
            .filter(|(root, package)| matches(root, package))
            .map(|(root, _)| root.clone())
            .collect()
    };
    if let Some(identity) = target.product_packages.get(product) {
        let referenced = project
            .local_package_bindings
            .values()
            .any(|own| own == identity);
        return (!referenced).then(|| matching(&|root, _| package_identity(root) == *identity));
    }
    if project.targets.contains_key(product) {
        return None;
    }
    let own_roots = project.local_package_roots();
    let by_product = matching(&|_, package| package.products.contains_key(product));
    if by_product.iter().any(|root| !own_roots.contains(root)) {
        return Some(by_product);
    }
    let own_offers = own_roots.iter().any(|root| {
        scope.get(root).is_some_and(|package| {
            package.products.contains_key(product) || package.targets.contains_key(product)
        })
    });
    if own_offers {
        return None;
    }
    // A product whose declaration could not be read is usually named like its target.
    Some(matching(&|_, package| {
        package.has_unread_products && package.targets.contains_key(product)
    }))
}

/// Every local package Xcode loads together with `project`: those of the
/// workspaces that contain it, those referenced by the projects of these
/// workspaces, and the local packages they depend on.
fn packages_in_scope<'a>(
    packages: &'a [SwiftPackageFacts],
    project: &SwiftPackageFacts,
    workspaces: &[ParsedWorkspace],
) -> BTreeMap<PathBuf, &'a SwiftPackageFacts> {
    let mut pending = project.local_package_roots();
    for workspace in workspaces {
        let contains = |package: &SwiftPackageFacts| {
            package
                .xcode
                .as_ref()
                .is_some_and(|origin| workspace.xcode_projects.contains(&origin.project_path))
        };
        if contains(project) {
            pending.extend(workspace.swift_packages.iter().cloned());
            for member in packages.iter().filter(|package| contains(package)) {
                pending.extend(member.local_package_roots());
            }
        }
    }
    let mut seen = BTreeSet::new();
    let mut scope = BTreeMap::new();
    while let Some(root) = pending.pop() {
        if !seen.insert(root.clone()) {
            continue;
        }
        let loaded = packages
            .iter()
            .find(|package| package.xcode.is_none() && package.package_root == root);
        if let Some(package) = loaded {
            pending.extend(package.local_package_roots());
            scope.insert(root, package);
        }
    }
    scope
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
