pub(in crate::codebase::rules) use super::{
    is_sha256_pinned, ImageVisit, YamlImageEvent, YamlImageRef,
};
use crate::codebase::yaml_document::Document;
use crate::fx::{FxHashMap, FxHashSet};

mod image_value;
mod traversal;
use image_value::normalize_image;

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;
pub(in crate::codebase::rules) const MAX_ALIAS_FINDING_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy)]
pub(in crate::codebase::rules) enum ImageTraversal {
    PinnedHash,
    ContainerPolicy { action: bool },
}

impl ImageTraversal {
    fn tracks_occurrences(self) -> bool {
        matches!(self, Self::ContainerPolicy { .. })
    }
}

pub(in crate::codebase::rules) fn visit_images_from_root(
    document: &Document,
    start_root: usize,
    traversal: ImageTraversal,
    mut on_event: impl FnMut(YamlImageEvent<'_>) -> ImageVisit,
) {
    let mut walker = ImageWalker {
        document,
        traversal,
        on_event: &mut on_event,
        active: FxHashSet::default(),
        normalized: FxHashMap::default(),
        root_index: 0,
        remaining: 0,
        limited: false,
    };
    let mut expansion_remaining = ALIAS_EXPANSION_ALLOWANCE;
    for (index, &root) in document.roots().iter().enumerate().skip(start_root) {
        let end = document.roots().get(index + 1).copied().unwrap_or(document.nodes.len());
        walker.root_index = index;
        walker.remaining = end.saturating_sub(root).saturating_mul(4).saturating_add(expansion_remaining);
        walker.limited = false;
        walker.inspect_root(root);
        expansion_remaining = expansion_remaining.min(walker.remaining);
        if walker.limited {
            let _ = (walker.on_event)(YamlImageEvent::Limited { root_line: document.nodes[root].line });
        }
    }
}

struct ImageWalker<'a, F> {
    document: &'a Document,
    traversal: ImageTraversal,
    on_event: &'a mut F,
    active: FxHashSet<usize>,
    normalized: FxHashMap<(usize, bool), Option<Option<&'a str>>>,
    root_index: usize,
    remaining: usize,
    limited: bool,
}

fn alias_line_of(doc: &Document, id: usize, parent: Option<usize>) -> Option<usize> {
    parent.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line))
}

impl<'a, F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'a, F> {
    fn normalize_scalar(&mut self, val: usize, docker_use: bool) -> Option<Option<&'a str>> {
        let key = (self.document.resolved_id(val), docker_use);
        *self.normalized.entry(key).or_insert_with(|| normalize_image(self.document, val, docker_use, self.traversal))
    }

    fn inspect_field(&mut self, parent: usize, key: &'static str, alias_line: Option<usize>, docker_use: bool) {
        if let Some((v, img)) = self.document.field(parent, key).and_then(|v| Some((v, self.normalize_scalar(v, docker_use)?))) {
            self.emit_field(parent, v, key, img, alias_line);
        }
    }

    fn emit_field(&mut self, parent: usize, val: usize, key: &'static str, image: Option<&'a str>, alias_line: Option<usize>) {
        let doc = self.document;
        let alias_line = alias_line_of(doc, parent, alias_line);
        let field_line = doc.field_line(parent, key).unwrap_or(doc.nodes[parent].line);
        self.emit(val, key, image, alias_line, field_line);
    }

    fn emit(&mut self, val: usize, key: &'static str, image: Option<&'a str>, alias_line: Option<usize>, field_line: usize) {
        if self.limited && self.traversal.tracks_occurrences() {
            return;
        }
        let doc = self.document;
        let line = if self.traversal.tracks_occurrences() {
            alias_line_of(doc, val, alias_line)
        } else {
            alias_line
        }.unwrap_or(field_line);
        let aliased = alias_line.is_some() || doc.is_alias(val);
        let item = YamlImageRef { root_index: self.root_index, resolved_id: doc.resolved_id(val), line, key, image, aliased };
        self.limited |= matches!((self.on_event)(YamlImageEvent::Image(item)), ImageVisit::Limited);
    }
}
