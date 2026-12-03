use super::super::{RULE_ID, options::CompiledOptions};
use super::super::policy::{diagnostic_bytes_with_custom_message, evaluate_image, finding};
use super::super::suppressed_budget::SuppressedBudget;
use super::{
    ScanOptions, YAML_IMAGE_ADVISORY_BUDGET_MESSAGE, YAML_IMAGE_FINDING_BUDGET_MESSAGE,
    YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE,
};
use crate::codebase::rules::github_actions_workflow_files::yaml_images::{
    ImageTraversal, ImageVisit, MAX_ALIAS_FINDING_BYTES, YamlImageEvent, visit_images_from_root,
};
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use no_mistakes_rule_kernel::suppression::SuppressionIndex;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(in crate::codebase::rules::container_image_policy) fn scan_document(
    document: &Document,
    start_root: usize,
    rel: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
    suppression_index: Option<&dyn SuppressionIndex>,
) {
    let scan_opts = ScanOptions {
        rel, policy, compiled: opts, suppression: suppression_index, custom_message: None,
    };
    scan_document_with_custom_message(document, start_root, &scan_opts, diagnostics);
}

pub(super) fn scan_document_with_custom_message(
    document: &Document,
    start_root: usize,
    scan_opts: &ScanOptions<'_>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let ScanOptions {
        rel, policy, compiled: opts, suppression: suppression_index, custom_message,
    } = *scan_opts;
    let mut current_root: Option<usize> = None;
    let mut retained_bytes: usize = 0;
    let mut finding_overflow_line = None;
    let mut retained_advisory_bytes: usize = 0;
    let mut suppressed_budget = SuppressedBudget::default();
    let mut dropped_advisories = FxHashSet::default();
    let mut clean_ids: FxHashSet<usize> = FxHashSet::default();
    let action = super::super::gha_kind(rel) == Some(true);
    visit_images_from_root(
        document,
        start_root,
        ImageTraversal::ContainerPolicy { action },
        |event| match event {
            YamlImageEvent::Image(item) => {
                if current_root != Some(item.root_index) {
                    current_root = Some(item.root_index);
                    retained_bytes = 0;
                    retained_advisory_bytes = 0;
                    dropped_advisories.clear();
                }
                let context = format!("`{}`", item.key);
                if item.aliased {
                    let directive = suppression_index
                        .and_then(|index| index.matching(RULE_ID, item.line.try_into().ok(), true));
                    if clean_ids.contains(&item.resolved_id)
                        || (directive.is_none() && dropped_advisories.contains(&item.resolved_id))
                    {
                        return ImageVisit::Continue;
                    }
                    if directive.is_some_and(|directive| {
                        suppressed_budget.exhausted_for(directive, MAX_ALIAS_FINDING_BYTES)
                    }) {
                        return ImageVisit::Continue;
                    }
                    let mut staged = AnalysisDiagnostics::default();
                    evaluate_workflow_image(
                        rel,
                        item.line,
                        &context,
                        item.image,
                        opts,
                        policy,
                        &mut staged,
                    );
                    if staged.findings.is_empty() && staged.advisories.is_empty() {
                        clean_ids.insert(item.resolved_id);
                        return ImageVisit::Continue;
                    }
                    if let Some(directive) = directive {
                        suppressed_budget.retain_with_custom_message(
                            directive,
                            staged,
                            MAX_ALIAS_FINDING_BYTES,
                            custom_message,
                            diagnostics,
                        );
                        return ImageVisit::Continue;
                    }
                    let next = retained_bytes.saturating_add(diagnostic_bytes_with_custom_message(
                        &staged.findings,
                        custom_message,
                    ));
                    if next > MAX_ALIAS_FINDING_BYTES {
                        finding_overflow_line = Some(item.line);
                        return ImageVisit::Limited;
                    }
                    retained_bytes = next;

                    let next_advisory = retained_advisory_bytes.saturating_add(
                        diagnostic_bytes_with_custom_message(&staged.advisories, custom_message),
                    );
                    if !staged.advisories.is_empty() && next_advisory > MAX_ALIAS_FINDING_BYTES {
                        if retained_advisory_bytes <= MAX_ALIAS_FINDING_BYTES {
                            diagnostics.unanalyzable(
                                policy,
                                finding(
                                    rel,
                                    item.line,
                                    "unanalyzable",
                                    YAML_IMAGE_ADVISORY_BUDGET_MESSAGE.to_owned(),
                                ),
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
                        YAML_IMAGE_FINDING_BUDGET_MESSAGE.to_owned(),
                    ));
                    return ImageVisit::Continue;
                }
                diagnostics.unanalyzable(
                    policy,
                    finding(
                        rel,
                        root_line,
                        "unanalyzable",
                        YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE.to_owned(),
                    ),
                );
                ImageVisit::Continue
            }
        },
    );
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
            finding(
                rel,
                line,
                "unanalyzable",
                format!("{context} image has an unsupported YAML value; quote the image name so this check can verify it."),
            ),
        );
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
