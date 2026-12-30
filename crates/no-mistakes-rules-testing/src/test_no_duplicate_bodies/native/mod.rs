use super::extract::{Segment, TestBody, TestSpan};
use crate::xctest::{judge_files, Parsed};
use rustc_hash::FxHashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod csharp;
pub(crate) mod go;
mod rust;
mod segments;
pub(crate) mod swift;

use segments::{collect_block_segments, hash_tag, test_span, ts_statement_segment};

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

use segments::extend_bounds;

pub fn push_block_body(node: Node<'_>, source: &str, suite: Option<u32>, out: &mut Vec<TestBody>) {
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let (segments, bounds) = collect_block_segments(body, source, |k| matches!(k, "{" | "}"));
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
        span: test_span(node, body, bounds),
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
    span: TestSpan,
    title: String,
    statements: Vec<Statement>,
    suite: Option<u32>,
) -> TestBody {
    TestBody {
        collecting_classes: Vec::new(),
        line,
        column,
        span,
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
    outer: Node<'_>,
    body: Node<'_>,
    source: &str,
    line: usize,
    title: String,
    suite: Option<u32>,
) -> Option<TestBody> {
    let (segments, bounds) = if matches!(body.kind(), "body_statement" | "block_body" | "block") {
        collect_block_segments(body, source, |_| false)
    } else {
        // A Kotlin expression body owns its operator as well as the operands.
        let (segment, seg_bounds) = ts_statement_segment(body, source);
        (vec![segment], seg_bounds)
    };
    (!segments.is_empty()).then_some(TestBody {
        collecting_classes: Vec::new(),
        line,
        column: 1,
        span: test_span(outer, body, bounds),
        title: Some(title),
        suite,
        segments,
        expression: false,
    })
}
