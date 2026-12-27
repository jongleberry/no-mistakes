use oxc_ast::ast::JSXText;
use oxc_ast_visit::Visit;
use std::{path::Path, sync::Arc};

#[derive(Default)]
struct Collector {
    ranges: Vec<(usize, usize)>,
}

impl<'a> Visit<'a> for Collector {
    fn visit_jsx_text(&mut self, text: &JSXText<'a>) {
        self.ranges
            .push((text.span.start as usize, text.span.end as usize));
    }
}

#[derive(Default)]
pub(super) struct SyntaxRanges {
    pub(super) jsx: Vec<(usize, usize)>,
    pub(super) comments: Vec<(usize, usize)>,
}

pub(super) fn collect(file: &str, content: &str) -> SyntaxRanges {
    if !matches!(
        Path::new(file).extension().and_then(|ext| ext.to_str()),
        Some("tsx" | "jsx" | "ts" | "js" | "mts" | "mjs" | "cts" | "cjs")
    ) {
        return SyntaxRanges::default();
    }
    no_mistakes_ts_facts::ast::with_recovered_program_status_observed(
        Path::new(file),
        Arc::from(content),
        || {},
        |program, source, _, _| {
            let mut collector = Collector::default();
            if file.ends_with("sx") {
                collector.visit_program(program);
            }
            // Raw URL and path fragments in text fixtures can also parse as
            // labels followed by // (https://host or uses: a//b/c@v1).
            let comments = program
                .comments
                .iter()
                .filter_map(|comment| {
                    let start = comment.span.start as usize;
                    let end = comment.span.end as usize;
                    let before = source[..start].chars().next_back();
                    let joined = before.is_some_and(|c| c == ':' || c.is_alphanumeric());
                    // Whitespace after // separates a comment from a path component.
                    let spaced =
                        source[start..].starts_with("// ") || source[start..].starts_with("//\t");
                    (!joined || spaced || comment.is_block()).then_some((start, end))
                })
                .collect();
            SyntaxRanges {
                jsx: collector.ranges,
                comments,
            }
        },
    )
    .unwrap_or_default()
}

pub(super) fn mask(content: &str, ranges: &[(usize, usize)]) -> String {
    let mut bytes = content.as_bytes().to_vec();
    for &(start, end) in ranges {
        for byte in &mut bytes[start..end] {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("masking JSX text preserves UTF-8")
}
