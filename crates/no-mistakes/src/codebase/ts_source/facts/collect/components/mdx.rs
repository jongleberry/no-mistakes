use markdown::mdast::Node;
use markdown::{to_mdast, Constructs, MdxSignal, ParseOptions};
use oxc_allocator::Allocator;
use oxc_span::{GetSpan, SourceType};
use std::path::Path;

// Preserve byte offsets and line breaks for OXC and all downstream consumers.
// Parse top-level MDX ESM blocks using markdown-rs's MDX grammar and OXC's
// parser so blocks spanning blank lines or immediately following comments/JSX
// are recognized, while fenced code, block quotes, and lists stay excluded.
pub(super) fn script(path: &Path, source: &str) -> Option<super::script::ScriptProjection> {
    let mut bytes: Vec<u8> = source
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let mut constructs = Constructs::mdx();
    constructs.frontmatter = true;
    let parse_path = path.to_path_buf();
    let options = ParseOptions {
        constructs,
        mdx_esm_parse: Some(Box::new(move |value| parse_mdx_esm(&parse_path, value))),
        ..ParseOptions::default()
    };
    let gap = match to_mdast(source, &options) {
        Ok(root) => {
            copy_mdx_esm(&root, source.as_bytes(), &mut bytes);
            None
        }
        Err(message) => Some(format!("MDX parse error: {message}")),
    };
    Some(super::script::ScriptProjection {
        text: String::from_utf8(bytes).ok()?,
        gap,
        jsx: true,
        allow_return: false,
    })
}

fn copy_mdx_esm(node: &Node, source: &[u8], bytes: &mut [u8]) {
    if let Node::MdxjsEsm(esm) = node {
        if let Some(pos) = &esm.position {
            let start = pos.start.offset.min(bytes.len());
            let end = pos.end.offset.min(bytes.len());
            bytes[start..end].copy_from_slice(&source[start..end]);
        }
        return;
    }
    if let Some(children) = node.children() {
        for child in children {
            copy_mdx_esm(child, source, bytes);
        }
    }
}

fn parse_mdx_esm(path: &Path, value: &str) -> MdxSignal {
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(path, &allocator, value, SourceType::tsx());
    if parsed.diagnostics.is_empty() {
        for stmt in &parsed.program.body {
            if !stmt.is_module_declaration() {
                return MdxSignal::Error(
                    "Unexpected statement in MDX ESM block; only import and export are allowed"
                        .into(),
                    stmt.span().start as usize,
                    Box::new("unexpected-statement".into()),
                    Box::new("mdx-esm".into()),
                );
            }
        }
        return MdxSignal::Ok;
    }
    let first = &parsed.diagnostics[0];
    let reason = first.to_string();
    let min_offset = parsed
        .diagnostics
        .iter()
        .flat_map(|err| err.labels.iter())
        .map(|label| label.offset() as usize)
        .min()
        .unwrap_or(value.len());
    let trimmed_len = value.trim_end().len();
    let is_eof = min_offset >= trimmed_len
        || reason.contains("EOF")
        || reason.contains("Unexpected end of file")
        || reason.contains("Unterminated");
    if is_eof {
        MdxSignal::Eof(
            reason,
            Box::new("unexpected-eof".into()),
            Box::new("mdx-esm".into()),
        )
    } else {
        MdxSignal::Error(
            reason,
            min_offset,
            Box::new("parse-error".into()),
            Box::new("mdx-esm".into()),
        )
    }
}
