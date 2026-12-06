use super::{CompiledOptions, RULE_ID};
use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn scan_files(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> (AnalysisDiagnostics, Vec<RuleFinding>) {
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut input_failures = Vec::new();
    let chunks: Vec<_> = files
        .par_iter()
        .map(|path| check_file(root, path, opts, sources, defer_suppression))
        .collect();
    for chunk in chunks {
        match chunk {
            Ok(per_file) => diagnostics.append(per_file),
            Err(finding) => input_failures.push(*finding),
        }
    }
    (diagnostics, input_failures)
}

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics, Box<RuleFinding>> {
    let rel = relative_slash_path(root, path);
    let source = super::super::github_actions_workflow_files::read_workflow_source(
        root, path, sources, RULE_ID,
    )?;
    if !defer_suppression && crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
    {
        return Ok(AnalysisDiagnostics::default());
    }
    let wrapper_rel = no_mistakes_rules_actions::action_timeout_pair::wrapper_rel(
        root,
        path,
        &opts.target_roots,
    );
    let value = super::super::github_actions_workflow_files::parse_yaml(
        root, path, sources, &source, RULE_ID, false,
    )?;
    let mut diagnostics = no_mistakes_rules_actions::action_timeout_pair::check_parsed(
        &rel,
        &wrapper_rel,
        &source,
        &value,
        opts,
    );
    if !defer_suppression {
        super::super::suppress_rule_findings_for_path(sources, path, &mut diagnostics.findings);
        super::super::suppress_rule_findings_for_path(sources, path, &mut diagnostics.advisories);
    }
    Ok(diagnostics)
}