use super::super::host::ActionsRuleHost;
use super::super::workflow_files::{parse_yaml, read_workflow_source};
use super::{CompiledOptions, RULE_ID};
use crate::action_timeout_pair::{check_parsed, wrapper_rel};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn scan_files(
    host: &impl ActionsRuleHost,
    opts: &CompiledOptions,
    files: &[PathBuf],
    defer_suppression: bool,
) -> (AnalysisDiagnostics, Vec<RuleFinding>) {
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut input_failures = Vec::new();
    let chunks: Vec<_> = files
        .par_iter()
        .map(|path| check_file(host, path, opts, defer_suppression))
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
    host: &impl ActionsRuleHost,
    path: &Path,
    opts: &CompiledOptions,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics, Box<RuleFinding>> {
    let root = host.root();
    let rel = relative_slash_path(root, path);
    let source = read_workflow_source(host, path, RULE_ID)?;
    if !defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
        return Ok(AnalysisDiagnostics::default());
    }
    let wrapper_rel = wrapper_rel(root, path, &opts.target_roots);
    let value = parse_yaml(host, path, &source, RULE_ID, false)?;
    let mut diagnostics = check_parsed(&rel, &wrapper_rel, &source, &value, opts);
    if !defer_suppression {
        host.suppress_for_path(path, &mut diagnostics.findings);
        host.suppress_for_path(path, &mut diagnostics.advisories);
    }
    Ok(diagnostics)
}
