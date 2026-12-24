use super::mapping::Expected;
use super::{build_path, Anchor, Options};
use std::collections::BTreeMap;
use std::path::Path;

/// The `baseDir` that makes wrong targets of a rule entry right.
pub(super) struct NeededBaseDir {
    pub(super) base_dir: String,
    /// The folders on disk leave no other reading: a mapped folder exists below
    /// this `baseDir`, and not below the configured one.
    pub(super) certain: bool,
}

/// The `baseDir` of an entry that was written relative to the tsconfig's folder
/// instead of the repository root, or `None` when its wrong targets have to
/// change.
///
/// One `baseDir` serves every alias of the entry, so it is not proposed when it
/// would break a target that is right today. A `baseDir` that already names the
/// tsconfig's folder was written from the root, unless the folder below it
/// exists: the repository path `web/src/*` in `web/tsconfig.json` would
/// otherwise ask for `web/web/src`.
pub(super) fn needed_base_dir(
    anchor: &Anchor,
    paths: &BTreeMap<String, Vec<String>>,
    opts: &Options,
) -> Option<NeededBaseDir> {
    let folder = build_path(&[&anchor.config_folder()?]);
    let configured = build_path(&[&opts.base_dir]);
    let written_from_root = Path::new(&configured).starts_with(&folder);
    let base_dir = build_path(&[&folder, &configured]);
    let mut corrects_a_target = false;
    let mut certain = false;
    for (alias, targets) in paths {
        for mapping in &opts.mappings {
            let (Some(current), Some(proposed)) = (
                Expected::of(alias, mapping, &configured),
                Expected::of(alias, mapping, &base_dir),
            ) else {
                continue;
            };
            for target in targets {
                let repo_path = anchor.repo_path(target);
                match (current.matches(&repo_path), proposed.matches(&repo_path)) {
                    (true, false) => return None,
                    (false, true) => {
                        let exists = anchor.has_folder(&build_path(&[&base_dir, &mapping.root]));
                        corrects_a_target |= exists || !written_from_root;
                        certain |= exists
                            && !anchor.has_folder(&build_path(&[&configured, &mapping.root]));
                    }
                    _ => {}
                }
            }
        }
    }
    corrects_a_target.then_some(NeededBaseDir { base_dir, certain })
}
