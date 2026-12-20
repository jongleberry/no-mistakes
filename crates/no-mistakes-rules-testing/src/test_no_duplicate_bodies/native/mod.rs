use super::extract::{Segment, TestBody};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use tree_sitter::Node;

mod csharp;
pub(crate) mod go;
mod rust;
pub(crate) mod swift;

pub fn is_native_test_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "cs" | "swift" | "go")
    )
}

pub fn collect(path: &Path, source: &str) -> Result<Vec<TestBody>, String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => rust::collect(source),
        Some("cs") => csharp::collect(source),
        Some("swift") => swift::collect(source),
        Some("go") => go::collect(source),
        _ => Ok(Vec::new()),
    }
}

pub(super) fn hash_tag(tag: impl Hash) -> u64 {
    let mut hasher = FxHasher::default();
    tag.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn ts_statement_segment(node: Node<'_>, source: &str) -> Segment {
    let mut tokens = Vec::new();
    let mut syntax = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.is_extra()
            || matches!(
                cur.kind(),
                "comment" | "line_comment" | "block_comment" | "multiline_comment"
            )
        {
            continue;
        }
        syntax.push(hash_tag((cur.kind(), cur.child_count())));
        if cur.child_count() == 0 {
            let kind = cur.kind();
            if kind == ";" {
                continue;
            }
            if let Some(bytes) = source.as_bytes().get(cur.byte_range()) {
                let len = bytes.len() as u32;
                tokens.extend_from_slice(&len.to_le_bytes());
                tokens.extend_from_slice(bytes);
            }
        } else {
            let mut cursor = cur.walk();
            let children: Vec<_> = cur.children(&mut cursor).collect();
            for child in children.into_iter().rev() {
                stack.push(child);
            }
        }
    }
    Segment { tokens, syntax }
}

pub(super) fn collect_block_segments(
    body: Node<'_>,
    source: &str,
    skip_kind: impl Fn(&str) -> bool,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        let kind = child.kind();
        if skip_kind(kind)
            || child.is_extra()
            || matches!(
                kind,
                "comment"
                    | "line_comment"
                    | "block_comment"
                    | "multiline_comment"
                    | "empty_statement"
            )
        {
            continue;
        }
        segments.push(ts_statement_segment(child, source));
    }
    segments
}

pub(crate) fn csharp_attr_resolver(source: &str, root: Node<'_>) -> CsharpUsings {
    let mut usings = CsharpUsings::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "using_directive" {
            let mut cursor = node.walk();
            let is_static = node.children(&mut cursor).any(|c| c.kind() == "static");
            if !is_static {
                let alias = node
                    .child_by_field_name("name")
                    .and_then(|n| source.get(n.byte_range()))
                    .map(normalize_cs_name);
                let target = node
                    .named_children(&mut cursor)
                    .filter(|n| !n.is_extra())
                    .last()
                    .and_then(|n| source.get(n.byte_range()))
                    .map(normalize_cs_name);
                if let Some(target) = target {
                    if let Some(alias) = alias {
                        usings.aliases.push((alias, target));
                    } else {
                        usings.namespaces.push(target);
                    }
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    usings
}

#[derive(Default)]
pub(crate) struct CsharpUsings {
    pub(crate) aliases: Vec<(String, String)>,
    pub(crate) namespaces: Vec<String>,
}

impl CsharpUsings {
    pub(crate) fn resolve_attr(&self, raw: &str) -> Vec<String> {
        let name = normalize_cs_name(raw);
        let name = name.strip_prefix("global::").unwrap_or(&name);
        let mut out = Vec::new();
        let head = name.split(['.', ':']).next().unwrap_or("");
        for (alias, target) in &self.aliases {
            if alias == head {
                let tail = &name[head.len()..];
                out.push(strip_attr_suffix(&format!("{target}{tail}")));
            }
        }
        if !out.is_empty() {
            return out;
        }
        let short = strip_attr_suffix(name);
        out.push(short.clone());
        for ns in &self.namespaces {
            out.push(format!("{ns}.{short}"));
        }
        out
    }
}

pub(super) fn normalize_cs_name(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<String>()
        .replace('@', "")
        .replace("::", ".")
        .trim_start_matches("global.")
        .to_string()
}

pub(super) fn push_block_body(
    node: Node<'_>,
    source: &str,
    suite: Option<u32>,
    out: &mut Vec<TestBody>,
) {
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let segments = collect_block_segments(body, source, |k| matches!(k, "{" | "}"));
    if segments.is_empty() {
        return;
    }
    let title = node
        .child_by_field_name("name")
        .and_then(|n| source.get(n.byte_range()))
        .map(str::to_string);
    out.push(TestBody {
        line: node.start_position().row + 1,
        column: node.start_position().column + 1,
        title,
        suite,
        segments,
        expression: false,
    });
}

fn strip_attr_suffix(name: &str) -> String {
    name.strip_suffix("Attribute").unwrap_or(name).to_string()
}
