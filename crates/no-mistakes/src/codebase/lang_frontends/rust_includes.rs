//! Follow literal includes that the extension-based Rust inventory missed.
use super::{ExternalPaths, LangFileFacts, OrdinaryWorkspace, RustMembers};
use crate::fx::FxHashSet;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Parsed = Result<(LangFileFacts, ExternalPaths, RustMembers), Arc<std::io::Error>>;
type Gaps = BTreeMap<PathBuf, &'static str>;

pub(super) fn parse_files(
    mut pending: Vec<PathBuf>,
    inventory: &crate::codebase::ts_source::FileInventory,
    roots: &[PathBuf],
    workspace: &OrdinaryWorkspace,
    parse: impl Fn(&Path) -> Parsed + Sync,
) -> (Vec<(PathBuf, Parsed)>, Gaps) {
    let mut gaps = Gaps::new();
    let mut seen = FxHashSet::default();
    let mut files = Vec::new();
    while !pending.is_empty() {
        let start = files.len();
        files.par_extend(pending.into_par_iter().map(|path| {
            let result = parse(&path);
            (path, result)
        }));
        pending = Vec::new();
        for (path, result) in &files[start..] {
            // Only later batches contain supplemental files. Keep the normal
            // .rs fallback for fragments and the existing build-script errors.
            let links = match result {
                Err(_) => {
                    if start > 0 {
                        gaps.insert(path.clone(), "Could not read the included Rust file.");
                    }
                    continue;
                }
                Ok((_, links, _)) if start > 0 && !links.is_parsed() => {
                    gaps.insert(
                        path.clone(),
                        "Could not parse the include as a Rust source file.",
                    );
                    continue;
                }
                Ok((_, links, _)) => links,
            };
            for target in &links.includes {
                if is_rs(target) || !seen.insert(target.clone()) {
                    continue;
                }
                if inventory
                    .classification_for_path(target)
                    .is_some_and(|kind| kind.target_is_file())
                    && roots.iter().any(|root| target.starts_with(root))
                    && !workspace.is_excluded_file(target)
                {
                    pending.push(target.clone());
                } else {
                    gaps.insert(
                        target.clone(),
                        "Included file is absent or outside the visible Rust package scope.",
                    );
                }
            }
        }
    }
    (files, gaps)
}

fn is_rs(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}
