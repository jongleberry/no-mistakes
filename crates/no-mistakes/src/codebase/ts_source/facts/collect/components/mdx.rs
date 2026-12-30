use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_span::{GetSpan, SourceType};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::path::Path;

// Preserve byte offsets and line breaks for OXC and all downstream consumers.
// Only top-level Markdown paragraphs containing valid ESM import/re-export
// declarations survive; code blocks, blockquotes, lists, and prose do not.
pub(super) fn script(path: &Path, source: &str) -> Option<super::script::ScriptProjection> {
    let mut bytes: Vec<u8> = source
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    let mut container_depth = 0usize;
    let mut top_paragraph: Option<std::ops::Range<usize>> = None;

    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        if let Some(para_range) = top_paragraph.as_ref() {
            if matches!(event, Event::End(TagEnd::Paragraph)) {
                let para_range = para_range.clone();
                top_paragraph = None;
                copy_esm_declarations(path, source, para_range, &mut bytes);
            }
            continue;
        }
        match event {
            Event::Start(Tag::Paragraph) if container_depth == 0 => {
                top_paragraph = Some(range);
            }
            Event::Start(_) => container_depth += 1,
            Event::End(_) => container_depth = container_depth.saturating_sub(1),
            _ => {}
        }
    }

    Some(super::script::ScriptProjection {
        text: String::from_utf8(bytes).ok()?,
        gap: None,
        jsx: false,
        allow_return: false,
    })
}

fn starts_with_esm_keyword(slice: &str) -> bool {
    let trimmed = slice.trim_start();
    let rest = trimmed
        .strip_prefix("import")
        .or_else(|| trimmed.strip_prefix("export"));
    let Some(rest) = rest else {
        return false;
    };
    rest.as_bytes()
        .first()
        .is_some_and(|b| !b.is_ascii_alphanumeric() && *b != b'_' && *b != b'$')
}

fn copy_esm_declarations(
    path: &Path,
    source: &str,
    range: std::ops::Range<usize>,
    bytes: &mut [u8],
) {
    let slice = &source[range.start..range.end];
    if !starts_with_esm_keyword(slice) {
        return;
    }
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(path, &allocator, slice, SourceType::tsx());
    let first_error_offset = parsed
        .diagnostics
        .iter()
        .flat_map(|err| err.labels.iter())
        .map(|label| label.offset())
        .min();

    for stmt in &parsed.program.body {
        let is_esm_edge = matches!(
            stmt,
            Statement::ImportDeclaration(_)
                | Statement::ExportAllDeclaration(_)
                | Statement::ExportFromDeclaration(_)
        );
        if !is_esm_edge {
            continue;
        }
        let span = stmt.span();
        if first_error_offset.is_some_and(|offset| span.end > offset) {
            continue;
        }
        let start = range.start + span.start as usize;
        let end = range.start + span.end as usize;
        bytes[start..end].copy_from_slice(&source.as_bytes()[start..end]);
    }
}
