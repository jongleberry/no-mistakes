use super::extract::{Segment, TestBody};
use crate::xctest::{judge_files, Parsed};
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod csharp;
pub(crate) mod go;
mod rust;
pub(crate) mod swift;

pub use no_mistakes_testing_engine::csharp_usings::CsharpUsings;
pub use no_mistakes_testing_engine::test_no_duplicate_bodies::is_native_test_source;
pub use swift::{parse as parse_swift, JudgedBodies, SwiftBodies};

pub fn judge_swift(
    parsed: Vec<(PathBuf, Parsed<(String, SwiftBodies)>)>,
) -> FxHashMap<PathBuf, Result<JudgedBodies, String>> {
    judge_files(parsed, |(display, found), scope| {
        swift::judge(&display, found, scope)
    })
}

/// Collects one file. Swift files need each other, so they go through
/// [`parse_swift`] and [`judge_swift`].
pub fn collect(path: &Path, source: &str) -> Result<Vec<TestBody>, String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => rust::collect(source),
        Some("cs") => csharp::collect(source),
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
            let start = stack.len();
            let mut cursor = cur.walk();
            stack.extend(cur.children(&mut cursor));
            stack[start..].reverse();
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

pub fn push_block_body(node: Node<'_>, source: &str, suite: Option<u32>, out: &mut Vec<TestBody>) {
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
        collecting_classes: Vec::new(),
        line: node.start_position().row + 1,
        column: node.start_position().column + 1,
        title,
        suite,
        segments,
        expression: false,
    });
}

/// Tokens of a single parsed Python statement. Length prefixes distinguish
/// adjacent names and literal text even after removing formatting trivia.
pub struct Statement(Segment);

impl Statement {
    pub fn python<'a, K: Hash>(items: impl Iterator<Item = (K, &'a str)>) -> Self {
        let mut tokens = Vec::new();
        let mut syntax = Vec::new();
        for (kind, text) in items {
            syntax.push(hash_tag(("python", kind)));
            tokens.extend_from_slice(&(text.len() as u32).to_le_bytes());
            tokens.extend_from_slice(text.as_bytes());
        }
        Self(Segment { tokens, syntax })
    }
}

pub fn statement_body(
    line: usize,
    column: usize,
    title: String,
    statements: Vec<Statement>,
    suite: Option<u32>,
) -> TestBody {
    TestBody {
        collecting_classes: Vec::new(),
        line,
        column,
        title: Some(title),
        suite,
        segments: statements
            .into_iter()
            .map(|statement| statement.0)
            .collect(),
        expression: false,
    }
}

pub fn block_body(
    body: Node<'_>,
    source: &str,
    line: usize,
    title: String,
    suite: Option<u32>,
) -> Option<TestBody> {
    let segments = if matches!(body.kind(), "body_statement" | "block_body" | "block") {
        collect_block_segments(body, source, |_| false)
    } else {
        // A Kotlin expression body owns its operator as well as the operands.
        vec![ts_statement_segment(body, source)]
    };
    (!segments.is_empty()).then_some(TestBody {
        collecting_classes: Vec::new(),
        line,
        column: 1,
        title: Some(title),
        suite,
        segments,
        expression: false,
    })
}
