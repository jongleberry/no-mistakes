use crate::codebase::swift::exports::SwiftVis;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::Path;

pub(super) type TargetKey<'a> = (&'a Path, &'a str);
pub(super) type TargetOwner<'a> = (&'a Path, &'a str, bool);
pub(super) type OwnerKey<'a> = (&'a str, &'a str, bool);
type TargetIndex<'a> = (
    FxHashMap<&'a Path, Vec<TargetOwner<'a>>>,
    FxHashMap<TargetKey<'a>, FxHashSet<&'a str>>,
);

pub(super) fn index_targets(facts: &SwiftFactMap) -> TargetIndex<'_> {
    let mut file_targets = FxHashMap::<&Path, Vec<TargetOwner<'_>>>::default();
    let mut target_types = FxHashMap::<TargetKey<'_>, FxHashSet<&str>>::default();
    for pkg in &facts.packages {
        let pkg_id = pkg.identity_path();
        for tgt in pkg.targets.values() {
            for member in &tgt.members {
                file_targets.entry(member.as_path()).or_default().push((
                    pkg_id,
                    tgt.name.as_str(),
                    tgt.is_test,
                ));
                if let Some(file) = facts.files.get(member) {
                    for part in &file.exports.contracts {
                        if !part.extension && !part.identity.contains('.') {
                            target_types
                                .entry((pkg_id, tgt.name.as_str()))
                                .or_default()
                                .insert(part.identity.as_str());
                        }
                    }
                }
            }
        }
    }
    (file_targets, target_types)
}

pub(super) fn find_ambiguous_owners<'a>(
    facts: &'a SwiftFactMap,
    declaration: &Path,
    target: &'a SwiftFileFacts,
    target_owners: &[TargetOwner<'_>],
    file_targets: &FxHashMap<&Path, Vec<TargetOwner<'_>>>,
) -> FxHashSet<OwnerKey<'a>> {
    let module = target.target.as_deref();
    let seen: FxHashSet<OwnerKey<'a>> = target
        .property_owners
        .iter()
        .map(|p| (local_owner(&p.owner, module), p.name.as_str(), p.is_static))
        .collect();
    let mut dupes = FxHashSet::default();
    for (path, file) in &facts.files {
        if path == declaration {
            continue;
        }
        let owners = file_targets
            .get(path.as_path())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if !is_same_target(target, file, target_owners, owners) {
            continue;
        }
        let other_mod = file.target.as_deref();
        for prop in &file.property_owners {
            let key = (
                local_owner(&prop.owner, other_mod),
                prop.name.as_str(),
                prop.is_static,
            );
            if seen.contains(&key) {
                dupes.insert(key);
            }
        }
    }
    dupes
}

pub(super) fn is_same_target(
    target: &SwiftFileFacts,
    file: &SwiftFileFacts,
    target_owners: &[TargetOwner<'_>],
    file_owners: &[TargetOwner<'_>],
) -> bool {
    if !target_owners.is_empty() && !file_owners.is_empty() {
        return target_owners.iter().any(|(pkg, name, _)| {
            file_owners
                .iter()
                .any(|(other_pkg, other_name, _)| pkg == other_pkg && name == other_name)
        });
    }
    target.target == file.target
}

pub(super) fn module_import(
    module: Option<&str>,
    file: &SwiftFileFacts,
    file_owners: &[TargetOwner<'_>],
) -> (bool, bool) {
    let Some(mod_name) = module else {
        return (false, false);
    };
    let is_test = file_owners.iter().any(|(_, _, t)| *t);
    let mut imported = false;
    let mut testable = false;
    for imp in file.exports.imports.iter().filter(|i| i.module == mod_name) {
        imported = true;
        if imp.testable && is_test {
            testable = true;
        }
    }
    (imported, testable)
}

pub(super) fn is_shadowed_by_target_type(
    ty: &str,
    file_owners: &[TargetOwner<'_>],
    target_types: &FxHashMap<TargetKey<'_>, FxHashSet<&str>>,
) -> bool {
    let root = ty.split('.').next().unwrap_or(ty);
    file_owners.iter().any(|(pkg, name, _)| {
        target_types
            .get(&(*pkg, *name))
            .is_some_and(|types| types.contains(root))
    })
}

pub(super) fn is_qualified_for(ty: &str, module: Option<&str>) -> bool {
    matches!(
        (ty.split_once('.'), module),
        (Some((prefix, _)), Some(mod_name)) if prefix == mod_name
    )
}

pub(super) fn vis_allows(vis: SwiftVis, same_package: bool, testable: bool) -> bool {
    match vis {
        SwiftVis::Public => true,
        SwiftVis::Package => same_package || testable,
        SwiftVis::Internal => testable,
    }
}

pub(super) fn local_owner<'a>(owner: &'a str, module: Option<&str>) -> &'a str {
    match owner.split_once('.') {
        Some((prefix, rest)) if Some(prefix) == module => rest,
        _ => owner,
    }
}
