use super::options::CompiledOptions;
use super::policy::{evaluate_image, finding};
use super::RULE_ID;
use crate::codebase::rules::github_actions_workflow_files::yaml_images::{
    visit_images_from_root, ImageVisit, YamlImageEvent, MAX_ALIAS_FINDING_BYTES,
};
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use std::path::Path;

pub(super) fn scan_workflow_file(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let content = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(err_finding) => {
            diagnostics.unanalyzable(policy, *err_finding);
            return diagnostics;
        }
    };
    let positional = sources.positional_yaml(path, &content);
    scan_document(&positional.document, 0, rel, opts, policy, &mut diagnostics);
    if positional.incomplete_line.is_some() {
        if let Some(recovery) = &positional.recovery {
            scan_document(
                recovery,
                positional.document.roots().len(),
                rel,
                opts,
                policy,
                &mut diagnostics,
            );
        }
        diagnostics.unanalyzable(
            policy,
            source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                "cannot parse YAML with comment locations",
            ),
        );
    }
    diagnostics
}

pub(super) fn scan_document(
    document: &Document,
    start_root: usize,
    rel: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut current_root: Option<usize> = None;
    let mut retained_bytes: usize = 0;
    let mut retained_advisory_bytes: usize = 0;
    let mut dropped_advisories = FxHashSet::default();
    let mut clean_ids: FxHashSet<usize> = FxHashSet::default();
    let action = super::gha_kind(rel) == Some(true);
    visit_images_from_root(document, start_root, action, |event| match event {
        YamlImageEvent::Image(item) => {
            if current_root != Some(item.root_index) {
                current_root = Some(item.root_index);
                retained_bytes = 0;
                retained_advisory_bytes = 0;
                dropped_advisories.clear();
            }
            if item.aliased && (clean_ids.contains(&item.resolved_id) || dropped_advisories.contains(&item.resolved_id)) {
                return ImageVisit::Continue;
            }
            let context = format!("`{}`", item.key);
            if item.aliased {
                let mut staged = AnalysisDiagnostics::default();
                evaluate_workflow_image(rel, item.line, &context, item.image, opts, policy, &mut staged);
                if staged.findings.is_empty() && staged.advisories.is_empty() {
                    clean_ids.insert(item.resolved_id);
                    return ImageVisit::Continue;
                }
                let next = retained_bytes.saturating_add(diagnostic_bytes(&staged.findings));
                if next > MAX_ALIAS_FINDING_BYTES {
                    return ImageVisit::Limited;
                }
                retained_bytes = next;

                let next_advisory = retained_advisory_bytes.saturating_add(diagnostic_bytes(&staged.advisories));
                if !staged.advisories.is_empty() && next_advisory > MAX_ALIAS_FINDING_BYTES {
                    if retained_advisory_bytes <= MAX_ALIAS_FINDING_BYTES {
                        diagnostics.unanalyzable(
                            policy,
                            finding(rel, item.line, "unanalyzable", "YAML image advisories exceeded their byte budget; subsequent image checks continued.".to_owned()),
                        );
                    }
                    retained_advisory_bytes = next_advisory;
                    dropped_advisories.insert(item.resolved_id);
                    staged.advisories.clear();
                } else {
                    retained_advisory_bytes = next_advisory;
                }
                diagnostics.append(staged);
            } else {
                evaluate_workflow_image(
                    rel,
                    item.line,
                    &context,
                    item.image,
                    opts,
                    policy,
                    diagnostics,
                );
            }
            ImageVisit::Continue
        }
        YamlImageEvent::Limited { root_line } => {
            retained_bytes = 0;
            diagnostics.unanalyzable(
                policy,
                finding(
                    rel,
                    root_line,
                    "unanalyzable",
                    "YAML image traversal exceeded its budget; simplify nested aliases so this check can verify the file.".to_owned(),
                ),
            );
            ImageVisit::Continue
        }
    });
}

fn diagnostic_bytes(findings: &[RuleFinding]) -> usize {
    findings.iter().map(|f| f.message.len() + f.file.len()).sum()
}

fn evaluate_workflow_image(
    rel: &str,
    line: usize,
    context: &str,
    image: Option<&str>,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if let Some(image) = image {
        evaluate_image(rel, line, context, image, opts, policy, diagnostics);
    } else {
        diagnostics.unanalyzable(
            policy,
            finding(rel, line, "unanalyzable", format!("{context} image has an unsupported YAML value; quote the image name so this check can verify it.")),
        );
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "workflow_tests.rs"]
mod tests;
