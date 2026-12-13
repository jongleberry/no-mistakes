use super::{check_timeout, HashMap, PathBuf, SwiftPackageFacts, SwiftTargetFacts};
use std::path::Path;

impl SwiftTargetFacts {
    fn contains_source(&self, relative: &Path) -> bool {
        let matches = |path: &PathBuf| relative.starts_with(path);
        !self.exclude.iter().any(matches)
            && self
                .sources
                .as_ref()
                .is_none_or(|paths| paths.iter().any(matches))
    }
}

// Record the same ownership used by parsing for discovery, including files
// that later fail to parse and targets sharing a name across packages.
pub(super) fn target_index(
    packages: &mut [SwiftPackageFacts],
    swift_files: &[PathBuf],
) -> HashMap<PathBuf, (String, bool)> {
    let mut index = HashMap::new();
    for file in swift_files.iter().take_while(|_| check_timeout().is_ok()) {
        let mut best: Option<(&mut SwiftTargetFacts, usize)> = None;
        for target in packages
            .iter_mut()
            .flat_map(|package| package.targets.values_mut())
        {
            let depth = target
                .roots
                .iter()
                .filter_map(|root| {
                    let relative = file.strip_prefix(root).ok()?;
                    target
                        .contains_source(relative)
                        .then(|| root.components().count())
                })
                .max();
            if let Some(depth) = depth {
                if best.as_ref().is_none_or(|(_, previous)| depth > *previous) {
                    best = Some((target, depth));
                }
            }
        }
        if let Some((target, _)) = best {
            target.members.push(file.clone());
            index.insert(file.clone(), (target.name.clone(), target.is_test));
        }
    }
    index
}
