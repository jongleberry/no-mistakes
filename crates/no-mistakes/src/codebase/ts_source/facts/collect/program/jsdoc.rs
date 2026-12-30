//! Parse only JSDoc tag payloads into dedicated JSDoc fact storage so they
//! never enter `TsFileFacts::imports` or `FileSymbols::imports`.
use crate::codebase::dependencies::extract::ExtractedImport;
use oxc_ast::ast::Program;

mod collector;
mod collector_type;
mod scan;

#[derive(Debug, Clone, Default)]
pub(crate) struct JsdocFacts {
    pub(crate) imports: Vec<ExtractedImport>,
    pub(crate) symbol_imports: Vec<JsdocSymbolImport>,
    pub(crate) gaps: Vec<JsdocImportGap>,
}

#[derive(Debug, Clone)]
pub(crate) struct JsdocSymbolImport {
    pub(crate) source: String,
    pub(crate) imported: String,
}

#[derive(Debug, Clone)]
pub(crate) struct JsdocImportGap {
    pub(crate) line: u32,
    pub(crate) text: String,
}

const JSDOC_TYPE_TAGS: &[&str] = &[
    "type",
    "typedef",
    "enum",
    "param",
    "arg",
    "argument",
    "returns",
    "return",
    "property",
    "prop",
    "this",
    "satisfies",
    "extends",
    "augments",
    "implements",
    "template",
    "throws",
    "yield",
    "yields",
];

pub(super) fn collect(program: &Program<'_>, plan: super::TsFactPlan) -> JsdocFacts {
    let source = program.source_text;
    let mut out = JsdocFacts::default();
    if !(plan.needs_import_facts() || plan.symbols)
        || !program.source_type.is_javascript()
        || !source.contains("import")
    {
        return out;
    }
    let mut collector = collector::Collector {
        out: &mut out,
        line: 0,
    };
    for comment in program.comments.iter().filter(|c| c.is_jsdoc()) {
        let mut span = comment.content_span();
        span.start += 1;
        let text = span.source_text(source);
        if !text.contains("import") {
            continue;
        }
        let doc = oxc_jsdoc::JSDoc::new(text, span);
        for tag in doc.tags() {
            let kind = tag.kind.parsed();
            let margin = scan::has_margin_star(source, tag.span.start as usize);
            collector.line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                source,
                tag.span.start as usize,
            );
            if kind == "import" {
                let raw = tag.comment().span.source_text(source);
                let clause = scan::strip_jsdoc_continuation_stars(raw, margin);
                collector.parse_import_clause(clause.trim());
                continue;
            }
            if kind == "example" {
                continue;
            }
            if let Some(ty) = tag.r#type() {
                let stripped = scan::strip_jsdoc_continuation_stars(ty.raw(), margin);
                let inner = stripped
                    .strip_prefix('{')
                    .and_then(|rest| rest.strip_suffix('}'))
                    .unwrap_or(&stripped)
                    .trim();
                if scan::find_import_type_offsets(inner).is_empty() {
                    continue;
                }
                if JSDOC_TYPE_TAGS.contains(&kind) {
                    collector.parse_type_expr(inner);
                } else {
                    collector.push_gap(inner);
                }
                continue;
            }
            let raw = tag.comment().span.source_text(source);
            let stripped = scan::strip_jsdoc_continuation_stars(raw, margin);
            let trimmed = stripped.trim();
            if trimmed.starts_with('{') {
                if !scan::find_import_type_offsets(trimmed).is_empty() {
                    collector.push_gap(trimmed);
                }
            } else if JSDOC_TYPE_TAGS.contains(&kind)
                && scan::starts_with_unbraced_import_type(trimmed)
            {
                collector.parse_type_expr(trimmed);
            }
        }
    }
    out
}
