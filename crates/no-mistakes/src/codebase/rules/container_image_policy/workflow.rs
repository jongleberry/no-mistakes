use super::options::CompiledOptions;
use super::policy::{diagnostic_bytes, evaluate_image, finding};
use super::suppressed_budget::SuppressedBudget;
use super::RULE_ID;
use crate::codebase::rules::github_actions_workflow_files::yaml_images::{
    visit_images_from_root, ImageTraversal, ImageVisit, YamlImageEvent, MAX_ALIAS_FINDING_BYTES,
};
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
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
    let suppression_index = sources.suppressions_for_path(path);
    let suppression_index = suppression_index.as_ref().map(|index| index as &dyn SuppressionIndex);
    scan_document(&positional.document, 0, rel, opts, policy, &mut diagnostics, suppression_index);
    if positional.incomplete_line.is_some() {
        if let Some(recovery) = &positional.recovery {
            scan_document(
                recovery,
                positional.document.roots().len(),
                rel,
                opts,
                policy,
                &mut diagnostics,
                suppression_index,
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
    suppression_index: Option<&dyn SuppressionIndex>,
) {
    let mut current_root: Option<usize> = None;
    let mut retained_bytes: usize = 0;
    let mut finding_overflow_line = None;
    let mut retained_advisory_bytes: usize = 0;
    let mut suppressed_budget = SuppressedBudget::default();
    let mut dropped_advisories = FxHashSet::default();
    let mut clean_ids: FxHashSet<usize> = FxHashSet::default();
    let action = super::gha_kind(rel) == Some(true);
    visit_images_from_root(document, start_root, ImageTraversal::ContainerPolicy { action }, |event| match event {
        YamlImageEvent::Image(item) => {
            if current_root != Some(item.root_index) {
                current_root = Some(item.root_index);
                retained_bytes = 0;
                retained_advisory_bytes = 0;
                dropped_advisories.clear();
            }
            let context = format!("`{}`", item.key);
            if item.aliased {
                let directive = suppression_index.and_then(|index| {
                    index.matching(RULE_ID, item.line.try_into().ok(), true)
                });
                if clean_ids.contains(&item.resolved_id)
                    || (directive.is_none() && dropped_advisories.contains(&item.resolved_id))
                {
                    return ImageVisit::Continue;
                }
                if directive.is_some_and(|directive| suppressed_budget.exhausted_for(directive, MAX_ALIAS_FINDING_BYTES)) {
                    return ImageVisit::Continue;
                }
                let mut staged = AnalysisDiagnostics::default();
                evaluate_workflow_image(rel, item.line, &context, item.image, opts, policy, &mut staged);
                if staged.findings.is_empty() && staged.advisories.is_empty() {
                    clean_ids.insert(item.resolved_id);
                    return ImageVisit::Continue;
                }
                if let Some(directive) = directive {
                    suppressed_budget.retain(directive, staged, MAX_ALIAS_FINDING_BYTES, diagnostics);
                    return ImageVisit::Continue;
                }
                let next = retained_bytes.saturating_add(diagnostic_bytes(&staged.findings));
                if next > MAX_ALIAS_FINDING_BYTES {
                    finding_overflow_line = Some(item.line);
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
            if let Some(line) = finding_overflow_line.take() {
                diagnostics.findings.push(finding(
                    rel,
                    line,
                    "unanalyzable",
                    "YAML image findings exceeded their byte budget; simplify the registry allowlist or repeated image references.".to_owned(),
                ));
                return ImageVisit::Continue;
            }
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
mod tests;
