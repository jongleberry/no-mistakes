//! The fragment-shaped export scan: what an importer must not bind.

use super::super::names::binding_name;
use crate::embedded::helpers::ExportedConstant;
use crate::embedded::tags::fragments::holds_fragment;
use crate::embedded::walk::resolve::compose::tag_shadowed;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{Declaration, Program, Statement};
use oxc_span::GetSpan;

/// Records a fragment entry for every top-level declarator whose value is,
/// holds or may be a fragment: a trusted tagged template, a call on the tag,
/// an object or array holding one, or a value typed as `SQLStatement`. Every
/// other export the importer binds, so it needs no entry at all.
pub(super) fn scan_fragment_exports(visitor: &mut ScopeVisitor<'_>, program: &Program<'_>) {
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(declaration) => Some(declaration.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => Some(declaration.as_ref()),
                _ => None,
            },
            _ => None,
        };
        let Some(declaration) = declaration else {
            continue;
        };
        for declarator in &declaration.declarations {
            let Some(name) = binding_name(&declarator.id) else {
                continue;
            };
            if visitor.exported_constants.contains_key(name) {
                continue;
            }
            let shaped = declarator.init.as_ref().is_some_and(|init| {
                holds_fragment(
                    init,
                    false,
                    &mut |shadowed| tag_shadowed(shadowed, visitor),
                    visitor.functions.imported_sql_tags(),
                )
            }) || sql_statement_typed(declarator, &visitor.sql_statement_types);
            if !shaped {
                continue;
            }
            let line = declarator
                .init
                .as_ref()
                .map(|init| byte_offset_to_line(visitor.source, init.span().start as usize))
                .unwrap_or(1);
            visitor.exported_constants.insert(
                name.to_string(),
                ExportedConstant {
                    fragment: true,
                    sql: RecoveredSql {
                        invocations: Default::default(),
                        origins: Vec::new(),
                        sql: String::new(),
                        line,
                        positions: Vec::new(),
                    },
                },
            );
        }
    }
}

/// Whether the declarator's annotation names a `SQLStatement` type.
fn sql_statement_typed(
    declarator: &oxc_ast::ast::VariableDeclarator<'_>,
    bindings: &std::collections::HashSet<String>,
) -> bool {
    use oxc_ast::ast::{TSType, TSTypeName};
    let Some(annotation) = &declarator.type_annotation else {
        return false;
    };
    let TSType::TSTypeReference(reference) = &annotation.type_annotation else {
        return false;
    };
    matches!(
        &reference.type_name,
        TSTypeName::IdentifierReference(identifier) if bindings.contains(identifier.name.as_str())
    )
}
