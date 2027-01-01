//! Extract ambient `declare module` names and leading triple-slash references
//! from a parsed TypeScript AST.
use super::super::refs::{parse_triple_slash_ref, TripleSlashRef};
use oxc_ast::ast::{Declaration, Program, Statement, TSModuleReference};
use oxc_span::GetSpan;

pub(super) fn collect_file_ambient_info(
    program: &Program<'_>,
) -> (Vec<String>, Vec<TripleSlashRef>) {
    let first_stmt = program.body.first().map_or(u32::MAX, |s| s.span().start);
    let triple_refs = program
        .comments
        .iter()
        .take_while(|comment| comment.span.end <= first_stmt)
        .filter(|comment| comment.is_line())
        .filter_map(|comment| {
            parse_triple_slash_ref(comment.content_span().source_text(program.source_text))
        })
        .collect();
    let is_module = program.body.iter().any(|statement| match statement {
        Statement::TSImportEqualsDeclaration(import) => matches!(
            &import.module_reference,
            TSModuleReference::ExternalModuleReference(_)
        ),
        other => matches!(
            other,
            Statement::ImportDeclaration(_)
                | Statement::ExportDeclaration(_)
                | Statement::ExportNamedDeclaration(_)
                | Statement::ExportAllDeclaration(_)
                | Statement::ExportFromDeclaration(_)
                | Statement::ExportDefaultDeclaration(_)
                | Statement::TSExportAssignment(_)
        ),
    });
    let names = if is_module {
        Vec::new()
    } else {
        program
            .body
            .iter()
            .filter_map(|statement| match statement.as_declaration() {
                Some(Declaration::TSExternalModuleDeclaration(module)) if module.declare => {
                    Some(no_mistakes_ts_facts::ast::js_literal(&module.id).into_owned())
                }
                _ => None,
            })
            .collect()
    };
    (names, triple_refs)
}
