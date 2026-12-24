use super::package_identity;
use crate::codebase::swift::xcode::workspace::ParsedWorkspace;
use crate::codebase::swift::{SwiftPackageFacts, SwiftTargetFacts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) type Scope<'a> = BTreeMap<PathBuf, &'a SwiftPackageFacts>;

/// Every local package Xcode loads together with `project`: those of the
/// workspaces that contain it, those referenced by the projects of these
/// workspaces, and the local packages they depend on.
pub(super) fn packages_in_scope<'a>(
    packages: &'a [SwiftPackageFacts],
    project: &SwiftPackageFacts,
    workspaces: &[ParsedWorkspace],
) -> Scope<'a> {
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

/// A product whose declaration could not be read is usually named like its target.
/// That target is linked, but the product can have more targets.
fn may_offer(package: &SwiftPackageFacts, product: &str) -> bool {
    package.has_unread_products && package.targets.contains_key(product)
}

/// The packages that may offer `product`, or `None` when the project already
/// resolves it through a package reference of its own.
pub(super) fn candidates(
    project: &SwiftPackageFacts,
    target: &SwiftTargetFacts,
    product: &str,
    scope: &Scope<'_>,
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
    let own_roots = project.local_package_roots();
    let is_own = |root: &Path| own_roots.iter().any(|own| own == root);
    let offers = |package: &SwiftPackageFacts| package.products.contains_key(product);
    if scope
        .iter()
        .any(|(root, package)| offers(package) && !is_own(root))
    {
        // A package the project references counts even when it was not read completely.
        return Some(matching(&|root, package| {
            offers(package) || (is_own(root) && may_offer(package, product))
        }));
    }
    let own_offers = scope.iter().any(|(root, package)| {
        is_own(root) && (offers(package) || package.targets.contains_key(product))
    });
    (!own_offers).then(|| matching(&|_, package| may_offer(package, product)))
}

/// What to report about a product, after `found` came from `candidates`.
pub(super) fn problem(
    target: &SwiftTargetFacts,
    product: &str,
    found: Option<&[PathBuf]>,
    scope: &Scope<'_>,
) -> Option<&'static str> {
    let identity = target.product_packages.get(product);
    let is_partial = |package: &SwiftPackageFacts| package.partial_products.contains(product);
    let offers = |root: &PathBuf| {
        let package = scope.get(root);
        package
            .is_some_and(|package| package.products.contains_key(product) && !is_partial(package))
    };
    match found {
        Some(roots @ [_, _, ..]) if roots.iter().all(offers) => {
            return Some("is offered by more than one local package, so all of them are linked. Rename one of the products");
        }
        Some([_, _, ..]) => {
            return Some("may be offered by more than one local package, because not all of their products could be read, so all of them are linked. Write the product names and targets of each `Package.swift` as literals");
        }
        _ => {}
    }
    // The packages that must offer the product, when the project names one.
    let mut named = scope
        .iter()
        .filter(|(root, _)| identity.is_none_or(|identity| package_identity(root) == *identity));
    let is_unread = |package: &SwiftPackageFacts| {
        let is_known =
            package.products.contains_key(product) || package.targets.contains_key(product);
        package.has_unread_products && !is_known
    };
    let offered = |(_, package): (_, &&SwiftPackageFacts)| package.products.contains_key(product);
    let is_guess = !named.clone().any(offered)
        && named
            .clone()
            .any(|(_, package)| may_offer(package, product));
    let missing = identity.is_some() || found.is_some_and(<[PathBuf]>::is_empty);
    if is_guess || named.clone().any(|(_, package)| is_partial(package)) {
        Some("is in a local package that could be read only in part. Write the product names and targets of each `Package.swift` as literals")
    } else if missing && named.any(|(_, package)| is_unread(package)) {
        Some("is not in a local package that could be read. Write the product names and targets of each `Package.swift` as literals")
    } else {
        None
    }
}
