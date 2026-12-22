use super::{
    check_timeout, is_swift_manifest_file, HashMap, PathBuf, SwiftFactMap, SwiftFileFacts,
    SwiftPackageFacts, SwiftTargetFacts,
};
use std::collections::BTreeSet;
use std::path::Path;

impl SwiftTargetFacts {
    pub(super) fn membership(&self, file: &Path) -> Option<(bool, usize)> {
        self.roots
            .iter()
            .filter_map(|root| {
                let relative = file.strip_prefix(root).ok()?;
                let matches = |path: &PathBuf| relative.starts_with(path);
                if self.exclude.iter().any(matches)
                    || self
                        .root_excludes
                        .get(root)
                        .is_some_and(|paths| paths.iter().any(matches))
                {
                    return None;
                }
                let depth = root.components().count();
                match &self.sources {
                    Some(paths) => paths
                        .iter()
                        .filter(|path| matches(path))
                        .map(|path| (true, depth + path.components().count()))
                        .max(),
                    None => Some((false, depth)),
                }
            })
            .max()
    }
}

// An explicit source match takes precedence over an inferred directory.
// Discovery retains all equally plausible targets even though source analysis
// needs one deterministic primary owner.
pub(super) fn target_index(
    packages: &mut [SwiftPackageFacts],
    swift_files: &[PathBuf],
) -> HashMap<PathBuf, (String, bool)> {
    let mut index: HashMap<PathBuf, (String, bool)> = HashMap::new();
    for package in packages.iter() {
        for target in package.targets.values() {
            for member in &target.members {
                index
                    .entry(member.clone())
                    .and_modify(|(_, is_test)| *is_test |= target.is_test)
                    .or_insert_with(|| (target.name.clone(), target.is_test));
            }
        }
    }
    for file in swift_files.iter().take_while(|_| check_timeout().is_ok()) {
        if index.contains_key(file) {
            for target in packages
                .iter_mut()
                .flat_map(|package| package.targets.values_mut())
                .filter(|target| !target.guessed_root && target.membership(file).is_some())
            {
                if !target.members.contains(file) {
                    target.members.push(file.clone());
                }
                if let Some((_, is_test)) = index.get_mut(file) {
                    *is_test |= target.is_test;
                }
            }
            continue;
        }
        let mut owners = Vec::new();
        let mut best = None;
        for target in packages
            .iter_mut()
            .flat_map(|package| package.targets.values_mut())
        {
            let Some(rank) = target.membership(file) else {
                continue;
            };
            // Conventional guesses only own files left unclaimed by resolved targets.
            let rank = (!target.guessed_root, rank);
            if Some(rank) > best {
                owners.clear();
                best = Some(rank);
            }
            if Some(rank) == best {
                owners.push(target);
            }
        }
        if let Some(primary) = owners.first() {
            index.insert(
                file.clone(),
                (
                    primary.name.clone(),
                    owners.iter().any(|owner| owner.is_test),
                ),
            );
            for owner in owners {
                owner.members.push(file.clone());
            }
        }
    }
    index
}

pub(super) fn collect_swift_source_files(
    all_files: &[PathBuf],
    package_facts: &[SwiftPackageFacts],
) -> Vec<PathBuf> {
    let explicit_members: BTreeSet<&PathBuf> = package_facts
        .iter()
        .flat_map(|pkg| pkg.targets.values())
        .flat_map(|t| t.members.iter())
        .collect();
    all_files
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter(|path| {
            path.extension().and_then(|ext| ext.to_str()) == Some("swift")
                && !is_swift_manifest_file(path)
                && (explicit_members.contains(path)
                    || package_facts.iter().any(|pkg| {
                        path.starts_with(&pkg.package_root)
                            || pkg
                                .targets
                                .values()
                                .any(|target| target.membership(path).is_some())
                    }))
        })
        .cloned()
        .collect()
}

pub(super) fn index_parsed_swift_files(
    facts: &mut SwiftFactMap,
    parsed: Vec<(PathBuf, Option<SwiftFileFacts>)>,
) {
    for (path, file) in parsed.into_iter().take_while(|_| check_timeout().is_ok()) {
        let Some(file) = file else {
            facts.unread_files.insert(path);
            continue;
        };
        if let Some(target) = &file.target {
            facts
                .files_by_target
                .entry(target.clone())
                .or_default()
                .insert(file.path.clone());
        }
        for declaration in &file.declarations {
            facts
                .declarations
                .entry(declaration.clone())
                .or_default()
                .insert(file.path.clone());
        }
        facts.files.insert(file.path.clone(), file);
    }
    for (pkg_idx, package) in facts.packages.iter().enumerate() {
        for target in package.targets.values() {
            for member in &target.members {
                if package.xcode.is_some() {
                    facts
                        .xcode_target_owners
                        .entry((member.clone(), target.name.clone()))
                        .or_default()
                        .push(pkg_idx);
                }
                if facts.files.contains_key(member) {
                    facts
                        .files_by_target
                        .entry(target.name.clone())
                        .or_default()
                        .insert(member.clone());
                }
            }
        }
    }
}
