use super::super::types::XCTestClass;
use super::super::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::dependencies::graph::swift_dependency_targets;
use std::collections::HashSet;

// An extension can inherit a typealias from a superclass declared in another
// module. Check each owner separately, including secondary target memberships.
pub(in crate::codebase::swift) fn retain_shadowed_tests(facts: &mut SwiftFactMap) {
    // A shared source has one set of filter facts. Never use a base found
    // in one target to narrow the command in another.
    let mut seen = HashSet::new();
    let mut shared = HashSet::new();
    for path in facts
        .packages
        .iter()
        .flat_map(|p| p.targets.values())
        .filter(|t| t.is_test)
        .flat_map(|t| &t.members)
    {
        if !seen.insert(path) {
            shared.insert(path);
        }
    }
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
            let local = local_xctest_bases(facts, target, &aliases);
            let bases: HashSet<_> = target
                .members
                .iter()
                .filter_map(|path| facts.files.get(path))
                .flat_map(|file| file.possible_bases.iter().cloned())
                .collect();
            for path in &target.members {
                if let Some(file) = facts.files.get_mut(path) {
                    if let Some(XCTestClass::Final(base)) = &file.xctest_class {
                        if package.xcode.is_none()
                            && !target.guessed_root
                            && !shared.contains(path)
                            && local.contains(base)
                        {
                            file.filter_blocker = None;
                            file.is_support = false;
                        }
                    }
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

fn local_xctest_bases(
    facts: &SwiftFactMap,
    target: &SwiftTargetFacts,
    aliases: &HashSet<String>,
) -> HashSet<String> {
    let mut local = HashSet::new();
    let mut declared = HashSet::new();
    let mut ambiguous = HashSet::new();
    for file in target
        .members
        .iter()
        .filter_map(|path| facts.files.get(path))
    {
        for (name, kind) in file.declarations.iter().zip(&file.declaration_kinds) {
            if *kind == "class" && !declared.insert(name.as_str()) {
                ambiguous.insert(name);
            }
        }
        if let Some(XCTestClass::Base(name)) = &file.xctest_class {
            local.insert(name.clone());
        }
    }
    local.retain(|name| {
        !declared.contains("XCTestCase")
            && !ambiguous.contains(name)
            && !aliases.contains(name)
            && !aliases.contains("XCTestCase")
    });
    local
}
