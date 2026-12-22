use super::super::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::dependencies::graph::swift_dependency_targets;
use std::collections::HashSet;

// An extension can inherit a typealias from a superclass declared in another
// module. Check each owner separately, including secondary target memberships.
pub(in crate::codebase::swift) fn retain_shadowed_tests(facts: &mut SwiftFactMap) {
    for package in &facts.packages {
        for target in package.targets.values().filter(|target| target.is_test) {
            if !target.members.iter().any(|path| {
                facts.files.get(path).is_some_and(|file| {
                    !file.result_names.is_empty() || !file.test_classes.is_empty()
                })
            }) {
                continue;
            }
            let aliases = visible_aliases(facts, package, target);
            let bases: HashSet<_> = target
                .members
                .iter()
                .filter_map(|path| facts.files.get(path))
                .flat_map(|file| file.possible_bases.iter().cloned())
                .collect();
            for path in &target.members {
                if let Some(file) = facts.files.get_mut(path) {
                    if file.test_classes.iter().any(|name| bases.contains(name)) {
                        file.filter_blocker
                            .get_or_insert("XCTest cases may run under a subclass");
                    }
                    if file.test_classes.iter().any(|name| aliases.contains(name)) {
                        file.filter_blocker = Some("XCTest owner may be a type alias");
                    }
                    if file.result_names.iter().any(|name| aliases.contains(name)) {
                        file.is_support = false;
                    }
                }
            }
        }
    }
}

fn visible_aliases<'a>(
    facts: &'a SwiftFactMap,
    package: &'a SwiftPackageFacts,
    target: &'a SwiftTargetFacts,
) -> HashSet<String> {
    let mut aliases = HashSet::new();
    let mut visited = HashSet::new();
    let mut pending = vec![(package, target)];
    while let Some((package, target)) = pending.pop() {
        if !visited.insert((package.identity_path(), &target.name)) {
            continue;
        }
        aliases.extend(
            target
                .members
                .iter()
                .filter_map(|path| facts.files.get(path))
                .flat_map(|file| file.aliases.iter().cloned()),
        );
        for dependency in &target.dependencies {
            for (key, names) in swift_dependency_targets(facts, package, target, dependency) {
                if let Some(owner) = facts.packages.iter().find(|p| p.identity_path() == key) {
                    pending.extend(
                        names
                            .iter()
                            .filter_map(|name| owner.targets.get(name).map(|t| (owner, t))),
                    );
                }
            }
        }
    }
    aliases
}
