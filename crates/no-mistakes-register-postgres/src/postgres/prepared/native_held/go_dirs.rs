//! Reads Go files by directory, because a package spreads its types and variables over files.
use super::{flow, go, NativeLang, Site};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Sites = Result<Vec<Site>, String>;

pub(crate) fn collect_go(
    files: &[PathBuf],
    sources: &SourceStore,
    plan: &CheckFactPlan,
) -> BTreeMap<PathBuf, Sites> {
    let selected = |path: &Path| {
        let mut scans = plan.postgres_held_scans.iter();
        scans.any(|scan| scan.includes(path))
    };
    let mut dirs: BTreeMap<Option<&Path>, Vec<&Path>> = BTreeMap::new();
    for path in files.iter().filter(|path| is_go(path)) {
        dirs.entry(path.parent()).or_default().push(path);
    }
    let observer = current();
    let sites: Vec<_> = dirs
        .into_par_iter()
        .map(|(_, paths)| {
            with_observer(observer.clone(), || {
                with_timing_kind(TimingKind::Parallel, || {
                    // The other files of the directory give types, variables and what functions do.
                    if paths.iter().any(|path| selected(path)) {
                        collect_dir(&paths, sources, selected)
                    } else {
                        Vec::new()
                    }
                })
            })
        })
        .collect();
    sites.into_iter().flatten().collect()
}

fn is_go(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "go")
}

fn collect_dir(
    paths: &[&Path],
    sources: &SourceStore,
    selected: impl Fn(&Path) -> bool,
) -> Vec<(PathBuf, Sites)> {
    let mut out = Vec::new();
    let mut read = Vec::new();
    for &path in paths {
        match sources.read_source_path(path) {
            Ok(source) => read.push((path, source)),
            Err(error) => {
                let message = format!("Could not read {} source: {error}", NativeLang::Go.label());
                out.push((path.to_owned(), Err(message)));
            }
        }
    }
    let texts: Vec<&str> = read.iter().map(|(_, source)| &**source).collect();
    for ((path, _), module) in read.iter().zip(go::extract_dir(&texts)) {
        if selected(path) {
            let sites = module.map(|module| flow::analyze(NativeLang::Go, &module));
            out.push(((*path).to_owned(), sites));
        }
    }
    out.retain(|(path, _)| selected(path));
    out
}
