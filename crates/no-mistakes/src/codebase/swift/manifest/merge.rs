use super::super::SwiftTargetFacts;
use std::collections::BTreeMap;
use std::path::Path;

/// Targets by name. A manifest that writes one name twice chooses between the
/// two (`isTest ? .testTarget(name: name) : .target(name: name)`, or `#if`). A
/// test target and another one are told apart by the folder that `has_files`.
/// Any other choice is not known, so the result holds what either can add.
pub(crate) fn targets_by_name(
    targets: impl IntoIterator<Item = SwiftTargetFacts>,
    has_files: impl Fn(&Path) -> bool,
) -> BTreeMap<String, SwiftTargetFacts> {
    let is_present = |target: &SwiftTargetFacts| target.roots.iter().any(|root| has_files(root));
    let mut by_name: BTreeMap<String, SwiftTargetFacts> = BTreeMap::new();
    for target in targets {
        let Some(known) = by_name.get_mut(&target.name) else {
            by_name.insert(target.name.clone(), target);
            continue;
        };
        let differs = known.is_test != target.is_test;
        match (is_present(known), is_present(&target)) {
            (true, false) if differs => {}
            (false, true) if differs => *known = target,
            _ => merge(known, target),
        }
    }
    by_name
}

fn merge(known: &mut SwiftTargetFacts, other: SwiftTargetFacts) {
    known.is_test |= other.is_test;
    known.guessed_root |= other.guessed_root;
    add_new(&mut known.dependencies, other.dependencies);
    known.local_dependencies.extend(other.local_dependencies);
    known.product_packages.extend(other.product_packages);
    known.import_packages.extend(other.import_packages);
    add_new(&mut known.resources, other.resources);
    add_new(&mut known.roots, other.roots);
    // Both alternatives exclude the narrower of two overlapping subtrees.
    let shared = other
        .exclude
        .iter()
        .filter(|path| known.exclude.iter().any(|parent| path.starts_with(parent)))
        .cloned()
        .collect();
    known
        .exclude
        .retain(|path| other.exclude.iter().any(|parent| path.starts_with(parent)));
    add_new(&mut known.exclude, shared);
    known.sources = known.sources.take().zip(other.sources).map(|(mut a, b)| {
        add_new(&mut a, b);
        a
    });
}

fn add_new<T: PartialEq>(known: &mut Vec<T>, other: Vec<T>) {
    for item in other {
        if !known.contains(&item) {
            known.push(item);
        }
    }
}
