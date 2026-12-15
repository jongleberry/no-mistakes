//! Drop closed-name proofs when any import in the file is unresolved.
use super::HeadProof;
use crate::query_annotation::heads::host::HeadHost;
use no_mistakes_ts_facts::extract::ExtractedImport;
use std::path::{Path, PathBuf};

pub fn retain(files: &mut impl HeadHost, resolve: &impl Fn(&str, &Path) -> Option<PathBuf>) {
    let blocked: Vec<PathBuf> = files
        .iter()
        .filter(|(path, file)| {
            file.heads
                .is_some_and(|heads| !heads.import_gated_finite.is_empty())
                && unresolved(file.imports, path, resolve)
        })
        .map(|(path, _)| path.clone())
        .collect();
    for path in blocked {
        let Some(heads) = files.heads_mut(&path) else {
            continue;
        };

        for span in heads.import_gated_finite.clone() {
            if matches!(heads.calls.get(&span), Some(HeadProof::Literal)) {
                heads.calls.insert(span, HeadProof::Unproven);
            }
        }
    }
}

fn unresolved(
    imports: &[ExtractedImport],
    from: &Path,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> bool {
    imports
        .iter()
        .any(|import| import.computed || resolve(&import.specifier, from).is_none())
}
