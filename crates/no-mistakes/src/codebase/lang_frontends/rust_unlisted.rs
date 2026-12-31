//! The files outside the listed packages that can compile a file of one. They
//! get no facts: only what they borrow counts.
use crate::codebase::dependencies::graph::rust_test_facts::{ordinary_links, ExternalPaths};
use crate::codebase::ts_source::SourceStore;
use crate::fx::PathSet;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn unlisted_links(
    all_files: &[PathBuf],
    listed: &[(PathBuf, ExternalPaths)],
    sources: &SourceStore,
) -> Vec<(PathBuf, ExternalPaths)> {
    let packages: PathSet = all_files
        .iter()
        .filter(|path| path.ends_with("Cargo.toml"))
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    let mut read: PathSet = listed.iter().map(|(path, _)| path.clone()).collect();
    // Start with these: a plain `mod child;` stays below its own folder, `include !(..)`
    // is one macro too, and an outside macro can get the name of a file. Later rounds
    // add including macros.
    let mut words: BTreeSet<String> = ["path", "include", ".rs\""].map(String::from).into();
    let mut macros = BTreeSet::new();
    let mut found: Vec<(PathBuf, ExternalPaths)> = Vec::new();
    while !words.is_empty() {
        let links = links_of_files_with(&words, all_files, &read, &packages, sources);
        read.extend(links.iter().map(|(path, _)| path.clone()));
        found.extend(links);
        // A call of a macro that includes a file can stand in any other file.
        let known = macros.clone();
        for (_, links) in listed.iter().chain(&found) {
            links.record_including_macros(&mut macros);
        }
        words = macros.difference(&known).cloned().collect();
    }
    found
}

fn links_of_files_with(
    words: &BTreeSet<String>,
    all_files: &[PathBuf],
    read: &PathSet,
    packages: &PathSet,
    sources: &SourceStore,
) -> Vec<(PathBuf, ExternalPaths)> {
    all_files
        .par_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs") && !read.contains(*path))
        .filter_map(|path| {
            // `rustc` cannot compile a file that cannot be read as UTF-8, so such a
            // file takes no other one.
            // ast-grep-ignore: no-discarded-source-read
            let source = sources.read_path(path).ok()?;
            if !words.iter().any(|word| source.contains(word)) {
                return None;
            }
            let package = path.ancestors().find(|dir| packages.contains(*dir));
            let links = links(path, &source, package, sources);
            Some((path.clone(), links))
        })
        .collect()
}

/// The files that `path` takes, also when it does not parse.
pub(super) fn links(
    path: &Path,
    source: &str,
    package: Option<&Path>,
    sources: &SourceStore,
) -> ExternalPaths {
    match syn::parse_file(source) {
        Ok(file) => {
            sources.project_cargo_docs(path, &file);
            ordinary_links(&file, None, path, package, |_| None).external_paths
        }
        Err(error) => {
            sources.record_rust_parse_error_line(path, error.span().start().line);
            ExternalPaths::unparsed(source)
        }
    }
}
