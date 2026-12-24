//! The files outside the listed packages that can compile a file of one. They
//! get no facts: only what they borrow counts.
use crate::codebase::dependencies::graph::rust_test_facts::{ordinary_links, ExternalPaths};
use crate::codebase::ts_source::SourceStore;
use crate::fx::PathSet;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn unlisted_links(
    all_files: &[PathBuf],
    listed: &[PathBuf],
    sources: &SourceStore,
) -> Vec<(PathBuf, ExternalPaths)> {
    let listed: PathSet = listed.iter().cloned().collect();
    let packages: PathSet = all_files
        .iter()
        .filter(|path| path.ends_with("Cargo.toml"))
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    all_files
        .par_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs") && !listed.contains(*path))
        .filter_map(|path| {
            // `rustc` cannot compile a file that cannot be read as UTF-8, so such a
            // file takes no other one.
            // ast-grep-ignore: no-discarded-source-read
            let source = sources.read_path(path).ok()?;
            // Without either word, a file takes none from another folder: a plain
            // `mod child;` stays below its own. `include !(..)` is one macro too.
            if !source.contains("path") && !source.contains("include") {
                return None;
            }
            let file = syn::parse_file(&source).ok()?;
            let package = path.ancestors().find(|dir| packages.contains(*dir));
            let links = ordinary_links(&file, None, path, package, |_| None).external_paths;
            Some((path.clone(), links))
        })
        .collect()
}
