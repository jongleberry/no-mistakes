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
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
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
    if let Err(error) = sources.parse_yaml_documents_path(path) {
        diagnostics.unanalyzable(
            policy,
            source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                format_args!("cannot parse YAML: {error}"),
            ),
        );
        return diagnostics;
    }
    let (doc, incomplete_line) = Document::parse_with_comments(&content);
    scan_document(&doc, 0, rel, opts, policy, &mut diagnostics);
    if incomplete_line.is_some() {
        if let Some(comment_free) = Document::parse_with_scalars(&content) {
            scan_document(
                &comment_free,
                doc.roots().len(),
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
    let mut clean_ids: FxHashSet<usize> = FxHashSet::default();
    visit_images_from_root(document, start_root, Document::scalar_or_primitive, |event| match event {
        YamlImageEvent::Image(item) => {
            if current_root != Some(item.root_index) {
                current_root = Some(item.root_index);
                retained_bytes = 0;
            }
            if item.aliased && clean_ids.contains(&item.resolved_id) {
                return ImageVisit::Continue;
            }
            let context = format!("`{}`", item.key);
            if item.aliased {
                let mut staged = AnalysisDiagnostics::default();
                evaluate_image(rel, item.line, &context, item.image, opts, policy, &mut staged);
                if staged.findings.is_empty() && staged.advisories.is_empty() {
                    clean_ids.insert(item.resolved_id);
                    return ImageVisit::Continue;
                }
                let added: usize = staged
                    .findings
                    .iter()
                    .chain(&staged.advisories)
                    .map(|f| f.message.len() + f.file.len())
                    .sum();
                let next = retained_bytes.saturating_add(added);
                if next > MAX_ALIAS_FINDING_BYTES {
                    return ImageVisit::Limited;
                }
                retained_bytes = next;
                diagnostics.append(staged);
            } else {
                evaluate_image(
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
