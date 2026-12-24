use super::mapping::Expected;
use super::{build_path, AliasMapping, Anchor, Options};
use std::collections::BTreeMap;
use std::path::Path;

/// The `baseDir` that makes wrong targets of a rule entry right.
pub(super) struct NeededBaseDir {
    pub(super) base_dir: String,
    configured: String,
    /// The configured `baseDir` was relative to `baseUrl`, not to the tsconfig.
    pub(super) from_base_url: bool,
}

/// What the folders on disk say about the wrong targets of one mapping.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Advice {
    /// The mapped folder exists only below the configured `baseDir`.
    ChangeTarget,
    /// The mapped folder exists only below the needed `baseDir`.
    ChangeBaseDir,
    /// Either can be meant.
    Either,
}

impl NeededBaseDir {
    /// Decided for each mapping: the folder of one mapping says nothing about
    /// the targets of another.
    pub(super) fn advice(&self, anchor: &Anchor, mapping: &AliasMapping) -> Advice {
        let exists = |base_dir: &str| anchor.has_folder(&build_path(&[base_dir, &mapping.root]));
        match (exists(&self.configured), exists(&self.base_dir)) {
            (true, false) => Advice::ChangeTarget,
            (false, true) if !self.from_base_url => Advice::ChangeBaseDir,
            _ => Advice::Either,
        }
    }

    /// The `root` that keeps a mapping at its folder once `baseDir` changes.
    pub(super) fn root_after_change(&self, anchor: &Anchor, mapping: &AliasMapping) -> String {
        anchor.relative(
            &self.base_dir,
            &build_path(&[&self.configured, &mapping.root]),
        )
    }

    /// How many targets this `baseDir` corrects, or `None` when it would break
    /// one that is right today: one `baseDir` serves every alias of the entry.
    ///
    /// A configured `baseDir` that already names `folder` was written from the
    /// root, unless the folder below it exists: the repository path `web/src/*`
    /// in `web/tsconfig.json` would otherwise ask for `web/web/src`.
    fn corrected_targets(
        &self,
        anchor: &Anchor,
        folder: &str,
        paths: &BTreeMap<String, Vec<String>>,
        mappings: &[AliasMapping],
    ) -> Option<usize> {
        let written_from_root = Path::new(&self.configured).starts_with(folder);
        let mut corrected = 0;
        for (alias, targets) in paths {
            for mapping in mappings {
                let (Some(current), Some(proposed)) = (
                    Expected::of(alias, mapping, &self.configured),
                    Expected::of(alias, mapping, &self.base_dir),
                ) else {
                    continue;
                };
                let exists = anchor.has_folder(&build_path(&[&self.base_dir, &mapping.root]));
                let may_correct = (exists || !written_from_root)
                    && self.advice(anchor, mapping) != Advice::ChangeTarget;
                for target in targets {
                    let repo_path = anchor.repo_path(target);
                    match (current.matches(&repo_path), proposed.matches(&repo_path)) {
                        (true, false) => return None,
                        (false, true) if may_correct => corrected += 1,
                        _ => {}
                    }
                }
            }
        }
        Some(corrected)
    }
}

/// The `baseDir` of an entry that was written relative to the tsconfig's folder,
/// or to the folder its targets start from (`baseUrl`), instead of the
/// repository root. `None` when the wrong targets have to change.
pub(super) fn needed_base_dir(
    anchor: &Anchor,
    paths: &BTreeMap<String, Vec<String>>,
    opts: &Options,
) -> Option<NeededBaseDir> {
    let mut best = None;
    let mut most = 0;
    let folders = [
        (anchor.config_folder(), false),
        (anchor.targets_folder(), anchor.has_base_url),
    ];
    for (folder, from_base_url) in folders {
        let Some(folder) = folder.map(|folder| build_path(&[&folder])) else {
            continue;
        };
        let configured = build_path(&[&opts.base_dir]);
        let needed = NeededBaseDir {
            base_dir: build_path(&[&folder, &configured]),
            configured,
            from_base_url,
        };
        let corrected = needed.corrected_targets(anchor, &folder, paths, &opts.mappings);
        // On a tie the tsconfig's own folder stays.
        if corrected.is_some_and(|corrected| corrected > most) {
            most = corrected.unwrap_or_default();
            best = Some(needed);
        }
    }
    best
}
