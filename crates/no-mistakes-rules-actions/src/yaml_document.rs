use granit_parser::ScalarStyle;
use std::collections::BTreeMap;

mod merge;
mod number;
mod parse;
mod parse_node;
mod ranges;
mod strict;
pub use ranges::{comment_and_block_scalar_ranges, SourceRange};
pub use strict::SingleDocumentError;

pub enum Kind {
    Mapping(Vec<usize>),
    Sequence(Vec<usize>),
    String(String),
    Alias(usize),
    Other,
}

pub struct Node {
    pub kind: Kind,
    pub line: usize,
    pub end_line: usize,
    pub flow: bool,
    pub scalar_style: Option<ScalarStyle>,
    merge_key: bool,
    explicit_tag: bool,
    pub primitive: Option<String>,
    pub raw: Option<String>,
    /// The source bytes of a node; for a collection, only those of its start.
    pub bytes: Option<std::ops::Range<usize>>,
}

pub struct Document {
    pub nodes: Vec<Node>,
    pub comments: BTreeMap<usize, String>,
    roots: Vec<usize>,
    primitive_values: BTreeMap<usize, serde_yaml::Value>,
    anchors: BTreeMap<usize, usize>,
}

impl Document {
    pub fn parse(source: &str) -> Option<Self> {
        let (document, failure) = parse::parse_internal(source, parse::ParseOptions::default());
        failure.is_none().then_some(document)
    }

    pub fn parse_with_scalars(source: &str) -> Option<Self> {
        let (document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: false,
            },
        );
        failure.is_none().then_some(document)
    }

    pub fn parse_with_comments(source: &str) -> (Self, Option<usize>) {
        let (mut document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: true,
            },
        );
        let incomplete_line = failure.map(|failure| {
            document.roots.truncate(failure.complete_roots);
            failure.document_start
        });
        (document, incomplete_line)
    }

    pub fn parse_lenient(source: &str) -> Self {
        parse::parse_internal(source, parse::ParseOptions::default()).0
    }

    pub fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            comments: BTreeMap::new(),
            roots: Vec::new(),
            primitive_values: BTreeMap::new(),
            anchors: BTreeMap::new(),
        }
    }

    pub fn resolved_id(&self, id: usize) -> usize {
        match self.nodes[id].kind {
            // YAML aliases cannot themselves declare anchors, so one hop suffices.
            Kind::Alias(target) => target,
            _ => id,
        }
    }

    pub fn resolved(&self, id: usize) -> &Node {
        &self.nodes[self.resolved_id(id)]
    }

    pub fn mapping(&self, id: usize) -> Option<&[usize]> {
        match &self.nodes.get(id).map(|_| self.resolved(id))?.kind {
            Kind::Mapping(children) => Some(children),
            _ => None,
        }
    }

    pub fn sequence(&self, id: usize) -> Option<&[usize]> {
        match &self.nodes.get(id).map(|_| self.resolved(id))?.kind {
            Kind::Sequence(children) => Some(children),
            _ => None,
        }
    }

    pub fn field_pair(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.mapping(id)?
            .as_chunks::<2>()
            .0
            .iter()
            .find(|pair| self.key(pair[0]) == Some(name))
            .map(|pair| (pair[0], pair[1]))
    }

    pub fn last_field_pair(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.mapping(id)?
            .as_chunks::<2>()
            .0
            .iter()
            .rfind(|pair| self.key(pair[0]) == Some(name))
            .map(|pair| (pair[0], pair[1]))
    }

    pub fn field(&self, id: usize, name: &str) -> Option<usize> {
        self.field_pair(id, name).map(|(_, value)| value)
    }

    pub fn field_line(&self, id: usize, name: &str) -> Option<usize> {
        self.field_pair(id, name)
            .map(|(key, _)| self.nodes[key].line)
    }

    pub fn key(&self, id: usize) -> Option<&str> {
        match &self.resolved(id).kind {
            Kind::String(key) => Some(key),
            _ => None,
        }
    }

    pub fn scalar(&self, id: usize) -> Option<&str> {
        self.key(id)
    }

    pub fn scalar_or_primitive(&self, id: usize) -> Option<&str> {
        let node = self.resolved(id);
        match &node.kind {
            Kind::String(text) => Some(text),
            Kind::Other => node.primitive.as_deref(),
            _ => None,
        }
    }

    pub fn is_alias(&self, id: usize) -> bool {
        matches!(
            self.nodes.get(id).map(|node| &node.kind),
            Some(Kind::Alias(_))
        )
    }

    pub fn is_merge_key(&self, id: usize) -> bool {
        self.resolved(id).merge_key
    }

    pub fn has_merge_key(&self, id: usize) -> bool {
        self.mapping(id).is_some_and(|children| {
            children
                .as_chunks::<2>()
                .0
                .iter()
                .any(|&[key, _]| self.is_merge_key(key))
        })
    }

    pub fn node_line(&self, id: usize) -> Option<usize> {
        self.nodes.get(id).map(|node| node.line)
    }

    pub fn roots(&self) -> &[usize] {
        &self.roots
    }

    pub fn comment(&self, line: usize) -> Option<&str> {
        self.comments.get(&line).map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
