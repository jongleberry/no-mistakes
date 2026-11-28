use super::{collect_report, ComplexityDemand, ComplexityReport};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{
    deduplicate_analysis_paths, relative_slash_path, FileInventory, SourceStore,
};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ComplexityApiOptions {
    pub root: Option<PathBuf>,
    pub files: Vec<PathBuf>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub count_optional_chaining: bool,
}

pub fn analyze_complexity(options: &ComplexityApiOptions) -> anyhow::Result<ComplexityReport> {
    let root = normalize_path(
        &std::env::current_dir()?.join(options.root.as_deref().unwrap_or(Path::new("."))),
    );
    anyhow::ensure!(
        root.is_dir(),
        "complexity root must be an existing directory: {}",
        root.display()
    );
    let include = GlobMatcher::new(&options.include, "complexity include")?;
    let exclude = GlobMatcher::new(&options.exclude, "complexity exclude")?;
    let raw_files = if options.files.is_empty() {
        crate::codebase::ts_source::discover_files(&root, &[])
    } else {
        options
            .files
            .iter()
            .map(|path| {
                normalize_path(&if path.is_absolute() {
                    path.clone()
                } else {
                    root.join(path)
                })
            })
            .collect()
    };
    let mut files = deduplicate_analysis_paths(raw_files.iter());
    files.retain(|path| {
        let rel = relative_slash_path(&root, path);
        (include.is_empty() || include.is_match(&rel)) && !exclude.is_match(&rel)
    });
    let session = AnalysisSession::new(crate::diagnostics::current());
    let sources = Arc::new(SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        session.observer().cloned(),
    ));
    let demand = ComplexityDemand::for_optional_chaining(options.count_optional_chaining);
    let mut ts_demand = BTreeMap::new();
    for path in &files {
        if crate::codebase::dependencies::extract::is_indexable(path) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts")) {
                ts_demand.insert(path.clone(), demand);
            }
        }
    }
    let ts_paths: Vec<PathBuf> = ts_demand.keys().cloned().collect();
    let facts = (!ts_paths.is_empty()).then(|| {
        let plan = CheckFactPlan {
            complexity_paths: Arc::new(ts_demand),
            ..Default::default()
        };
        collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &root,
            (ts_paths, Vec::new()),
            plan,
            None,
            Arc::clone(&sources),
        )
    });
    collect_report(
        &root,
        &files,
        options.count_optional_chaining,
        facts.as_ref(),
        &sources,
    )
}
