use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
pub(crate) use no_mistakes_rules_actions::consistent_action_pins::{
    build_exclude_globset, Options,
};
pub use no_mistakes_rules_actions::consistent_action_pins::RULE_ID;
use no_mistakes_rules_actions::consistent_action_pins::{
    collect_parsed_yaml, evaluate_pins_with_suppression, is_workflow_or_action_path,
    malformed_yaml_finding, FileCollection, ParsedYamlInput,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let outputs: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            let selected = super::selected_rule_files(root, config, rule, files)?;
            let findings = scan(root, &opts, &selected, sources, defer_suppression);
            super::file_diagnostics::application(
                root,
                sources,
                config,
                rule,
                findings,
                defer_suppression,
                super::file_diagnostics::InputUncertainty::ReadOrParse,
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let exclude_set = build_exclude_globset(&opts.exclude_paths);
    let collected: Vec<FileCollection> = files
        .par_iter()
        .map(|path| collect_file_with_sources(path, root, &exclude_set, sources))
        .collect();
    let mut all_pins = Vec::new();
    let mut findings = Vec::new();
    for item in collected {
        all_pins.extend(item.pins);
        findings.extend(item.findings);
    }
    findings.extend(evaluate_pins_with_suppression(all_pins, defer_suppression));
    findings
}

fn collect_file_with_sources(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    sources: &SourceStore,
) -> FileCollection {
    let rel = relative_slash_path(root, path);
    if exclude_set.is_match(rel.as_str()) || !is_workflow_or_action_path(&rel, path) {
        return FileCollection::default();
    }
    let content = match super::source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => {
            return FileCollection {
                pins: Vec::new(),
                findings: vec![*finding],
            };
        }
    };
    match sources.parse_yaml_documents_path(path) {
        Ok(_) => {
            let positional = sources.positional_yaml(path, &content);
            let mut collected = collect_parsed_yaml(ParsedYamlInput {
                path,
                root,
                file: &rel,
                doc: &positional.document,
                incomplete_line: positional.incomplete_line,
                recovery: positional.recovery.as_ref(),
                content: &content,
            });
            if let Some(index) = sources.suppressions_for_path(path) {
                for pin in &mut collected.pins {
                    pin.suppressed = index
                        .matching(RULE_ID, pin.line.try_into().ok(), true)
                        .is_some();
                }
            }
            collected
        }
        Err(error) => FileCollection {
            pins: Vec::new(),
            findings: vec![malformed_yaml_finding(path, root, &error.to_string())],
        },
    }
}
