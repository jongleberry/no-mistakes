use granit_parser::ScalarStyle;
use std::collections::BTreeMap;

mod merge;
mod number;
mod parse;

pub(crate) enum Kind {
    Mapping(Vec<usize>),
    Sequence(Vec<usize>),
    String(String),
    Alias(usize),
    Other,
}

pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) line: usize,
    pub(crate) end_line: usize,
    pub(crate) flow: bool,
    pub(crate) scalar_style: Option<ScalarStyle>,
    merge_key: bool,
    pub(crate) primitive: Option<String>,
}

pub(crate) struct Document {
    pub(crate) nodes: Vec<Node>,
    pub(crate) comments: BTreeMap<usize, String>,
    roots: Vec<usize>,
    anchors: BTreeMap<usize, usize>,
}

impl Document {
    pub(crate) fn parse(source: &str) -> Option<Self> {
        let (document, failure) = parse::parse_internal(source, parse::ParseOptions::default());
        failure.is_none().then_some(document)
    }

    pub(crate) fn parse_with_scalars(source: &str) -> Option<Self> {
        let (document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: false,
            },
        );
        failure.is_none().then_some(document)
    }

    pub(crate) fn parse_single_with_scalars(source: &str) -> Result<Self, usize> {
        let (document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: false,
            },
        );
        if let Some((_, line)) = failure {
            return Err(line);
        }
        match document.roots.as_slice() {
            [_] => Ok(document),
            [_, additional, ..] => Err(document.nodes[*additional].line),
            [] => Err(1),
        }
    }

    pub(crate) fn parse_with_comments(source: &str) -> (Self, Option<usize>) {
        let (mut document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: true,
            },
        );
        let incomplete_line = failure.map(|(complete_roots, line)| {
            document.roots.truncate(complete_roots);
            line
        });
        (document, incomplete_line)
    }

    pub(crate) fn parse_lenient(source: &str) -> Self {
        parse::parse_internal(source, parse::ParseOptions::default()).0
    }

    pub(super) fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            comments: BTreeMap::new(),
            roots: Vec::new(),
            anchors: BTreeMap::new(),
        }
    }

    pub(crate) fn resolved_id(&self, id: usize) -> usize {
        match self.nodes[id].kind {
            // YAML aliases cannot themselves declare anchors, so one hop suffices.
            Kind::Alias(target) => target,
            _ => id,
        }
    }

    pub(crate) fn resolved(&self, id: usize) -> &Node {
        &self.nodes[self.resolved_id(id)]
    }

    pub(crate) fn mapping(&self, id: usize) -> Option<&[usize]> {
        match &self.nodes.get(id).map(|_| self.resolved(id))?.kind {
            Kind::Mapping(children) => Some(children),
            _ => None,
        }
    }

    pub(crate) fn sequence(&self, id: usize) -> Option<&[usize]> {
        match &self.nodes.get(id).map(|_| self.resolved(id))?.kind {
            Kind::Sequence(children) => Some(children),
            _ => None,
        }
    }

    pub(crate) fn field_pair(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.mapping(id)?
            .as_chunks::<2>()
            .0
            .iter()
            .find(|pair| self.key(pair[0]) == Some(name))
            .map(|pair| (pair[0], pair[1]))
    }

    pub(crate) fn last_field_pair(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.mapping(id)?
            .as_chunks::<2>()
            .0
            .iter()
            .rfind(|pair| self.key(pair[0]) == Some(name))
            .map(|pair| (pair[0], pair[1]))
    }

    pub(crate) fn field(&self, id: usize, name: &str) -> Option<usize> {
        self.field_pair(id, name).map(|(_, value)| value)
    }

    pub(crate) fn field_line(&self, id: usize, name: &str) -> Option<usize> {
        self.field_pair(id, name)
            .map(|(key, _)| self.nodes[key].line)
    }

    pub(crate) fn key(&self, id: usize) -> Option<&str> {
        match &self.resolved(id).kind {
            Kind::String(key) => Some(key),
            _ => None,
        }
    }

    pub(crate) fn scalar(&self, id: usize) -> Option<&str> {
        self.key(id)
    }

    pub(crate) fn scalar_or_primitive(&self, id: usize) -> Option<&str> {
        let node = self.resolved(id);
        match &node.kind {
            Kind::String(text) => Some(text),
            Kind::Other => node.primitive.as_deref(),
            _ => None,
        }
    }

    pub(crate) fn is_alias(&self, id: usize) -> bool {
        matches!(
            self.nodes.get(id).map(|node| &node.kind),
            Some(Kind::Alias(_))
        )
    }

    pub(crate) fn node_line(&self, id: usize) -> Option<usize> {
        self.nodes.get(id).map(|node| node.line)
    }

    pub(crate) fn roots(&self) -> &[usize] {
        &self.roots
    }

    pub(crate) fn comment(&self, line: usize) -> Option<&str> {
        self.comments.get(&line).map(String::as_str)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
