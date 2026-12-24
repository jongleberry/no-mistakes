use super::mapping::Expected;
use super::{build_path, Anchor, Options};
use std::collections::BTreeMap;
use std::path::Path;

/// The `baseDir` this rule entry needs when it was written relative to the
/// tsconfig's folder instead of the repository root, or `None` when its wrong
/// targets have to change.
///
/// One `baseDir` serves every alias of the entry, so it is not proposed when it
/// would break a target that is right today. It must also lead to a mapped
/// folder on disk: the repository path `web/src/*` in `web/tsconfig.json` would
/// otherwise ask for `web/web/src`.
pub(super) fn needed_base_dir(
    anchor: &Anchor,
    paths: &BTreeMap<String, Vec<String>>,
    opts: &Options,
) -> Option<String> {
    let base_dir = build_path(&[&anchor.config_folder()?, &opts.base_dir]);
    let mut corrects_a_target = false;
    for (alias, targets) in paths {
        for mapping in &opts.mappings {
            let (Some(current), Some(proposed)) = (
                Expected::of(alias, mapping, &opts.base_dir),
                Expected::of(alias, mapping, &base_dir),
            ) else {
                continue;
            };
            for target in targets {
                let repo_path = anchor.repo_path(target);
                match (current.matches(&repo_path), proposed.matches(&repo_path)) {
                    (true, false) => return None,
                    (false, true) if !corrects_a_target => {
                        let folder = build_path(&[&base_dir, &mapping.root]);
                        corrects_a_target = anchor.root.join(Path::new(&folder)).is_dir();
                    }
                    _ => {}
                }
            }
        }
    }
    corrects_a_target.then_some(base_dir)
}
