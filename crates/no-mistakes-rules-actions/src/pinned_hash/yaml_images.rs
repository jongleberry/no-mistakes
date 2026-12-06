use super::RULE_ID;
use crate::yaml_document::Document;
use crate::yaml_images::{
    is_sha256_pinned, visit_images_from_root, ImageTraversal, ImageVisit, YamlImageEvent,
    MAX_ALIAS_FINDING_BYTES,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHashMap;

pub(super) fn append_images(document: &Document, file: &str, findings: &mut Vec<RuleFinding>) {
    append_images_from_root(document, 0, file, findings);
}

pub(super) fn append_images_from_root(
    document: &Document,
    start_root: usize,
    file: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let mut image_state: FxHashMap<usize, (bool, bool)> = FxHashMap::default();
    let mut current_root: Option<usize> = None;
    let mut retained_bytes: usize = 0;
    visit_images_from_root(
        document,
        start_root,
        ImageTraversal::PinnedHash,
        |event| match event {
            YamlImageEvent::Image(item) => {
                let Some(image) = item.image else {
                    return ImageVisit::Continue;
                };
                if current_root != Some(item.root_index) {
                    current_root = Some(item.root_index);
                    retained_bytes = 0;
                }
                let (expression, is_pinned) =
                    *image_state.entry(item.resolved_id).or_insert_with(|| {
                        let expr = image.contains("${{");
                        (expr, !expr && is_sha256_pinned(image))
                    });
                if is_pinned {
                    return ImageVisit::Continue;
                }
                let message = if expression {
                    format!(
                        "{file}:{}: `{}` image is an expression; cannot verify its digest",
                        item.line, item.key
                    )
                } else {
                    format!(
                    "{file}:{}: `{}` image `{}` must be pinned with `@sha256:<64-hex-digest>`; resolve and pin the image digest",
                    item.line, item.key, image
                )
                };
                if item.aliased {
                    let next_bytes = retained_bytes.saturating_add(message.len());
                    if next_bytes > MAX_ALIAS_FINDING_BYTES {
                        return ImageVisit::Limited;
                    }
                    retained_bytes = next_bytes;
                }
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_owned(),
                    file: file.to_owned(),
                    line: item.line,
                    message,
                    import: None,
                    target: expression.then(|| "unanalyzable".to_owned()),
                    uncovered_lines: Vec::new(),
                });
                ImageVisit::Continue
            }
            YamlImageEvent::Limited { root_line } => {
                retained_bytes = 0;
                findings.push(RuleFinding {
                causes: Vec::new(),
                rule: RULE_ID.to_owned(),
                file: file.to_owned(),
                line: root_line,
                message: "cannot verify github-actions-pinned-hash: YAML image traversal exceeded its budget; simplify nested aliases so this check can verify the file".to_owned(),
                import: None,
                target: Some("unanalyzable".to_owned()),
                uncovered_lines: Vec::new(),
            });
                ImageVisit::Continue
            }
        },
    );
}

#[cfg(test)]
mod tests;
