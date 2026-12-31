use super::{
    csharp::is_csharp_file_gutted, csharp_declarations::parse_csharp_tree, csharp_http,
    normalize_path, project::parse_project, project_index::project_index, DotnetConfigProject,
    DotnetFactMap, DotnetProjectFacts,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) struct EvaluatedProjects {
    pub(super) facts: DotnetFactMap,
    pub(super) uncertain_resolution_projects: FxHashMap<PathBuf, BTreeSet<PathBuf>>,
    pub(super) project_by_file: std::collections::HashMap<PathBuf, PathBuf>,
    pub(super) cs_files: Vec<PathBuf>,
}

pub(super) fn evaluate_configured_projects(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&SourceStore>,
) -> EvaluatedProjects {
    let normalized_root = normalize_path(root);
    let items = super::linked_items::candidates(all_files, sources);
    let inventory_set = super::project::build_inventory_set(root, all_files);
    let project_facts: Vec<(PathBuf, Option<DotnetProjectFacts>, Vec<String>)> = projects
        .par_iter()
        .map(|project| {
            let path = normalize_path(&crate::config::resolve(
                &normalized_root,
                Path::new(&project.project),
            ));
            let (parsed, warnings) = parse_project(root, &items, &inventory_set, project, sources);
            (path, parsed, warnings)
        })
        .collect();

    let mut facts = DotnetFactMap::default();
    for (path, project, warnings) in project_facts {
        facts.warnings.extend(warnings);
        if let Some(project) = project {
            facts.projects.insert(project.project_path.clone(), project);
        } else {
            facts.failed_projects.insert(path);
        }
    }
    let project_by_file = project_index(&facts.projects);
    let mut uncertain_resolution_projects: FxHashMap<PathBuf, BTreeSet<PathBuf>> = fx_map();
    for project in facts.projects.values() {
        facts
            .files_by_project
            .entry(project.project_path.clone())
            .or_default()
            .extend(project.compile_files.iter().cloned());
        // Another project can own a file that a multi-framework project compiles
        // under a condition. Its names still bind in both.
        let conditional = project
            .without_framework
            .then_some(&project.speculative_files);
        for file in project
            .uncertain_removed_files
            .iter()
            .chain(conditional.into_iter().flatten())
            // Every confirmed link supplies a resolution scope, even when
            // another compilation is the representative for this path.
            .chain(project.compile_files.iter().filter(|file| {
                !project.speculative_files.contains(*file)
                    && project_by_file.get(*file) != Some(&project.project_path)
            }))
        {
            uncertain_resolution_projects
                .entry(file.clone())
                .or_default()
                .insert(project.project_path.clone());
        }
    }

    let cs_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter(|path| project_by_file.contains_key(*path))
        .cloned()
        .collect();

    EvaluatedProjects {
        facts,
        uncertain_resolution_projects,
        project_by_file,
        cs_files,
    }
}

/// Lightweight scan for `tests plan swift` to check whether any C# file in a
/// configured .NET project can carry a path back into Swift: serves a route,
/// is unread/gutted where routes are allowed, or (when `check_http_calls` is
/// true) makes an HTTP call.
pub(crate) fn dotnet_may_affect_swift_plan(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: &SourceStore,
    session: &AnalysisSession,
    check_http_calls: bool,
    may_serve: impl Fn(&Path) -> bool + Sync,
) -> bool {
    if projects.is_empty() {
        return false;
    }
    let evaluated = evaluate_configured_projects(root, all_files, projects, Some(sources));
    let candidates: Vec<&PathBuf> = evaluated
        .cs_files
        .iter()
        .filter(|path| check_http_calls || may_serve(path))
        .collect();
    let scanned = AtomicUsize::new(0);
    let found = candidates.par_iter().any(|path| {
        scanned.fetch_add(1, Ordering::Relaxed);
        let serves = may_serve(path);
        let Some(source) = read_or_record(path, SourceLanguage::Csharp, sources) else {
            return serves;
        };
        let tree = parse_csharp_tree(&source);
        if serves
            && (!csharp_http::extract_http_route_facts_from_tree(&tree, &source).is_empty()
                || (tree.root_node().has_error() && is_csharp_file_gutted(&tree, &source)))
        {
            return true;
        }
        check_http_calls
            && !crate::codebase::lang_frontends::extract_dotnet_facts_from_tree(&tree, &source)
                .is_empty()
    });
    let count = scanned.load(Ordering::Relaxed);
    if count > 0 {
        session.record_work("dotnet_frontends.file_extractions", count as u64);
    }
    found
}
