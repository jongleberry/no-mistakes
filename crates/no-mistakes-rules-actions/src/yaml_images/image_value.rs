use super::{Document, ImageTraversal};

pub(super) fn normalize_image(
    document: &Document,
    id: usize,
    docker_use: bool,
    traversal: ImageTraversal,
) -> Option<Option<&str>> {
    if docker_use {
        return document
            .scalar(id)?
            .trim()
            .strip_prefix("docker://")
            .map(|image| Some(image.trim()));
    }
    if matches!(traversal, ImageTraversal::PinnedHash) {
        return document.scalar(id).map(|raw| Some(raw.trim()));
    }
    if let Some(raw) = document.scalar(id) {
        return (!raw.is_empty() && raw != "docker://").then(|| {
            let image = raw.trim();
            Some(image.strip_prefix("docker://").unwrap_or(image).trim())
        });
    }
    if document.mapping(id).is_some() || document.sequence(id).is_some() {
        return Some(None);
    }
    document.scalar_or_primitive(id).map(|raw| {
        if raw.eq_ignore_ascii_case("true") {
            Some("true")
        } else if raw.eq_ignore_ascii_case("false") {
            Some("false")
        } else {
            None
        }
    })
}
