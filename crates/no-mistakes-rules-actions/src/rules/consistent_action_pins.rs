use super::file_diagnostics::{application, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use crate::consistent_action_pins::{
    build_exclude_globset, collect_parsed_yaml, evaluate_pins_with_suppression,
    is_workflow_or_action_path, malformed_yaml_finding, FileCollection, Options, ParsedYamlInput,
    RULE_ID,
};
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::checked_source;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let outputs: Result<Vec<_>> = host
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            let selected = host
                .select_rule_files(rule, files, FileSelection::default())?
                .files;
            let findings = scan(host, &opts, &selected, defer_suppression);
            application(
                host,
                rule,
                findings,
                defer_suppression,
                InputUncertainty::ReadOrParse,
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    let _ = root;
    Ok(sorted(diagnostics))
}

fn scan(
    host: &impl ActionsRuleHost,
    opts: &Options,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let exclude_set = build_exclude_globset(&opts.exclude_paths);
    let collected: Vec<FileCollection> = files
        .par_iter()
        .map(|path| collect_file_with_sources(host, path, &exclude_set))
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
    host: &impl ActionsRuleHost,
    path: &Path,
    exclude_set: &GlobSet,
) -> FileCollection {
    let root = host.root();
    let rel = relative_slash_path(root, path);
    if exclude_set.is_match(rel.as_str()) || !is_workflow_or_action_path(&rel, path) {
        return FileCollection::default();
    }
    let content = match checked_source(host, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => {
            return FileCollection {
                pins: Vec::new(),
                findings: vec![*finding],
            };
        }
    };
    match host.parse_yaml_documents_path(path) {
        Ok(()) => {
            let positional = host.positional_yaml(path, &content);
            let mut collected = collect_parsed_yaml(ParsedYamlInput {
                path,
                root,
                file: &rel,
                doc: &positional.document,
                incomplete_line: positional.incomplete_line,
                recovery: positional.recovery.as_ref(),
                content: &content,
            });
            if let Some(index) = host.load_index(root, path, false) {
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
            findings: vec![malformed_yaml_finding(path, root, &error)],
        },
    }
}
