//! Parse only JSDoc tag payloads. OXC owns comment boundaries, tag structure,
//! import clauses and type syntax, including nested import types.
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_symbols::{extract_symbols_from_program, FileSymbols, NamedImport};
use oxc_ast::ast::{Program, Statement, TSImportType, TSImportTypeQualifier};
use oxc_ast_visit::{walk, Visit};
use std::path::Path;

pub(super) fn collect(
    program: &Program<'_>,
    plan: super::TsFactPlan,
    imports: &mut Vec<ExtractedImport>,
    symbols: Option<&mut FileSymbols>,
) -> usize {
    let source = program.source_text;
    let start = imports.len();
    if !(plan.needs_import_facts() || plan.symbols)
        || !program.source_type.is_javascript()
        || !source.contains("import")
    {
        return 0;
    }
    let mut collector = Collector {
        imports,
        symbols,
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
            let clause = kind == "import";
            let fragment = if clause {
                format!("import {}", tag.comment().parsed())
            } else if matches!(
                kind,
                "type"
                    | "typedef"
                    | "param"
                    | "arg"
                    | "argument"
                    | "returns"
                    | "return"
                    | "property"
                    | "prop"
                    | "this"
                    | "satisfies"
                    | "extends"
                    | "augments"
                    | "implements"
                    | "template"
                    | "throws"
                    | "yield"
                    | "yields"
            ) {
                let Some(ty) = tag.r#type() else { continue };
                if !ty.parsed().contains("import") {
                    continue;
                }
                let body = oxc_jsdoc::parser::jsdoc_parts::JSDocCommentPart::new(ty.raw(), ty.span)
                    .parsed();
                format!("type T = {}", &body[1..body.len() - 1])
            } else {
                continue;
            };
            collector.line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                source,
                tag.span.start as usize,
            );
            collector.parse(&fragment, clause);
        }
    }
    imports.len() - start
}

struct Collector<'a> {
    imports: &'a mut Vec<ExtractedImport>,
    symbols: Option<&'a mut FileSymbols>,
    line: u32,
}

impl Collector<'_> {
    fn parse(&mut self, fragment: &str, clause: bool) {
        let arena = oxc_allocator::Allocator::default();
        let parsed = crate::ast::parse(
            Path::new("jsdoc.ts"),
            &arena,
            fragment,
            oxc_span::SourceType::ts(),
        );
        if parsed.diagnostics.is_empty() {
            match parsed.program.body.as_slice() {
                [Statement::ImportDeclaration(decl)] if clause && decl.specifiers.is_some() => {
                    self.push(
                        no_mistakes_ts_facts::ast::js_literal(&decl.source).into_owned(),
                        false,
                    );
                    if let Some(symbols) = &mut self.symbols {
                        for mut name in
                            extract_symbols_from_program(&parsed.program, fragment).imports
                        {
                            name.line = self.line;
                            name.is_type_only = true;
                            symbols.imports.push(name);
                        }
                    }
                    return;
                }
                [Statement::TSTypeAliasDeclaration(alias)] if !clause => {
                    self.visit_ts_type(&alias.type_annotation);
                    return;
                }
                _ => {}
            }
        }
        self.push(fragment.to_owned(), true);
    }

    fn push(&mut self, specifier: String, computed: bool) {
        self.imports.push(ExtractedImport {
            specifier,
            kind: ImportKind::Type,
            line: self.line,
            computed,
            function_scope: None,
            function_scope_id: None,
            side_effect_only: false,
            re_export: false,
            runtime_reachable: false,
            mixed_type_and_value: false,
        });
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_ts_import_type(&mut self, import: &TSImportType<'a>) {
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        self.push(source.clone(), false);
        if let Some(symbols) = &mut self.symbols {
            let mut qualifier = import.qualifier.as_ref();
            while let Some(TSImportTypeQualifier::QualifiedName(name)) = qualifier {
                qualifier = Some(&name.left);
            }
            let name = match qualifier {
                Some(TSImportTypeQualifier::Identifier(id)) => id.name.as_str(),
                _ => "*",
            };
            symbols.imports.push(NamedImport {
                source,
                imported: name.into(),
                local: name.into(),
                line: self.line,
                is_type_only: true,
                is_require: false,
            });
        }
        walk::walk_ts_import_type(self, import);
    }
}
