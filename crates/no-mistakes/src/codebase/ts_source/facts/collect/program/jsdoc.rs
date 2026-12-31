//! Parse only JSDoc tag payloads into dedicated JSDoc fact storage so they
//! never enter `TsFileFacts::imports` or `FileSymbols::imports`.
use crate::codebase::dependencies::extract::ExtractedImport;
use oxc_ast::ast::Program;

mod collector;
mod collector_type;
mod namespace;
mod namespace_visit;
mod scan;

#[derive(Debug, Clone, Default)]
#[doc(hidden)]
pub struct JsdocFacts {
    #[doc(hidden)]
    pub imports: Vec<ExtractedImport>,
    pub(crate) symbol_imports: Vec<JsdocSymbolImport>,
    pub(crate) gaps: Vec<JsdocImportGap>,
}

#[derive(Debug, Clone)]
pub(crate) struct JsdocSymbolImport {
    pub(crate) source: String,
    pub(crate) imported: String,
    /// For `*` imports: `Some(names)` when every JSDoc reference to an
    /// `@import * as ns` alias reads specific members (empty if unused);
    /// `None` when the whole namespace is referenced (unqualified
    /// `import(...)` / `typeof import(...)` or bare `ns`).
    pub(crate) members: Option<Vec<String>>,
    /// True for inline `import(...)`, used `@import * as ns`, or `@import`
    /// whose local name appears in a JSDoc type tag; false for unused `@import`.
    pub(crate) used_in_jsdoc: bool,
}

impl JsdocSymbolImport {
    pub(crate) fn matches_export(&self, symbol: &str) -> bool {
        let exported = symbol.split('.').next().unwrap_or(symbol);
        if self.imported != "*" {
            return self.imported == exported;
        }
        self.members
            .as_ref()
            .is_none_or(|members| members.iter().any(|name| name == exported))
    }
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

/// Tags where TypeScript allows the type braces to be omitted (unlike tags
/// whose unbraced text is a parameter/property name or prose description).
const UNBRACED_TYPE_TAGS: &[&str] = &[
    "type",
    "this",
    "enum",
    "satisfies",
    "extends",
    "augments",
    "implements",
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
    let has_at_import = source.contains("@import");
    let mut type_payloads: Vec<(u32, String)> = Vec::new();
    let mut collector = collector::Collector {
        out: &mut out,
        line: 1,
        bindings: Vec::new(),
    };
    // Oxc emits comments and their tags in source order. Count each LF once,
    // including lines in skipped comments, instead of rescanning every prefix.
    let mut previous = 0;
    for comment in program.comments.iter().filter(|c| c.is_jsdoc()) {
        let mut span = comment.content_span();
        span.start += 1;
        let text = span.source_text(source);
        if !text.contains("import") && !has_at_import {
            continue;
        }
        let doc = oxc_jsdoc::JSDoc::new(text, span);
        for tag in doc.tags() {
            let kind = tag.kind.parsed();
            let start = tag.span.start as usize;
            let margin = scan::has_margin_star(source, start);
            collector.line +=
                memchr::memchr_iter(b'\n', &source.as_bytes()[previous..start]).count() as u32;
            previous = start;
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
                let is_type_tag = JSDOC_TYPE_TAGS.contains(&kind);
                if has_at_import && is_type_tag {
                    type_payloads.push((collector.line, inner.to_owned()));
                }
                let found = scan::scan_import_types(inner);
                if found.offsets.is_empty() && !found.skipped_template_import {
                    continue;
                }
                if is_type_tag && !found.offsets.is_empty() {
                    collector.parse_type_expr(inner, &found.offsets, found.skipped_template_import);
                } else {
                    collector.push_gap(inner);
                }
                continue;
            }
            let raw = tag.comment().span.source_text(source);
            let stripped = scan::strip_jsdoc_continuation_stars(raw, margin);
            let trimmed = stripped.trim();
            if trimmed.starts_with('{') {
                let found = scan::scan_import_types(trimmed);
                if !found.offsets.is_empty() || found.skipped_template_import {
                    collector.push_gap(trimmed);
                }
            } else if UNBRACED_TYPE_TAGS.contains(&kind) {
                if has_at_import && !trimmed.is_empty() {
                    type_payloads.push((collector.line, trimmed.to_owned()));
                }
                let found = scan::scan_import_types(trimmed);
                if !found.offsets.is_empty() {
                    collector.parse_type_expr(
                        trimmed,
                        &found.offsets,
                        found.skipped_template_import,
                    );
                } else if found.skipped_template_import {
                    collector.push_gap(trimmed);
                }
            }
        }
    }
    let bindings = collector.bindings;
    if !bindings.is_empty() {
        namespace::resolve_imported_bindings(
            &mut out.symbol_imports,
            &mut out.gaps,
            &bindings,
            &type_payloads,
        );
    }
    out
}
