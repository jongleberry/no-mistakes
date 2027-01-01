//! The fragment-shaped export scan: what an importer must not bind.

#[path = "fragment_scan/assignments.rs"]
mod assignments;
#[path = "fragment_scan/returns.rs"]
mod returns;
#[path = "fragment_scan/shape.rs"]
mod shape;

use crate::embedded::helpers::ExportedConstant;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Declaration, Program, Statement};
use oxc_span::GetSpan;

pub(in crate::embedded::walk) use shape::may_be_fragment;

/// Records a fragment entry for every top-level declarator whose value is,
/// holds or may be a fragment: a trusted tagged template, a call on the tag,
/// an object or array holding one, or a value typed as `SQLStatement`. Every
/// other value export can bind without a fragment entry. Call results need
/// a separate return summary, including any module dependencies.
pub(super) fn scan_fragment_exports(visitor: &mut ScopeVisitor<'_>, program: &Program<'_>) {
    let mut records = crate::fx::FxHashSet::default();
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
            let shaped = declarator
                .init
                .as_ref()
                .is_some_and(|init| may_be_fragment(visitor, init))
                || sql_statement_typed(declarator, &visitor.sql_statement_types);
            if !shaped {
                if declaration.kind == oxc_ast::ast::VariableDeclarationKind::Const {
                    if let Some(name) = literal_record(declarator) {
                        records.insert(name);
                    }
                }
                continue;
            }
            let line = declarator
                .init
                .as_ref()
                .map(|init| byte_offset_to_line(visitor.source, init.span().start as usize))
                .unwrap_or(1);
            // A destructuring pattern shares the initializer's shape with every
            // name it binds: any one of them may be the fragment.
            for name in pattern_names(&declarator.id) {
                if visitor.exported_constants.contains_key(name) {
                    continue;
                }
                visitor.exported_constants.insert(
                    name.to_string(),
                    ExportedConstant {
                        numeric: false,
                        member_read: None,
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
    returns::note_fragment_returns(visitor, program, &records);
    assignments::note_assignment_fragments(visitor, program);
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

/// Every name a binding pattern introduces: itself for an identifier, or each
/// bound leaf of an object or array pattern, rest elements included.
fn pattern_names<'a>(pattern: &'a oxc_ast::ast::BindingPattern<'_>) -> Vec<&'a str> {
    use oxc_ast::ast::BindingPattern;
    match pattern {
        BindingPattern::BindingIdentifier(ident) => vec![ident.name.as_str()],
        BindingPattern::ObjectPattern(object) => {
            let mut names = Vec::new();
            for property in &object.properties {
                names.extend(pattern_names(&property.value));
            }
            if let Some(rest) = &object.rest {
                names.extend(pattern_names(&rest.argument));
            }
            names
        }
        BindingPattern::ArrayPattern(array) => {
            let mut names = Vec::new();
            for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                names.extend(pattern_names(element));
            }
            if let Some(rest) = &array.rest {
                names.extend(pattern_names(&rest.argument));
            }
            names
        }
        BindingPattern::AssignmentPattern(assignment) => pattern_names(&assignment.left),
    }
}

// Files without SQL tags or calls may have no lexical fragment index.
// Preserve their literal defaults while the declarations are in hand.
fn literal_record<'a>(decl: &oxc_ast::ast::VariableDeclarator<'a>) -> Option<&'a str> {
    use oxc_ast::ast::{BindingPattern, Expression, ObjectPropertyKind};
    let BindingPattern::BindingIdentifier(id) = &decl.id else {
        return None;
    };
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(decl.init.as_ref()?) else {
        return None;
    };
    object.properties.iter().all(|p| matches!(p,
        ObjectPropertyKind::ObjectProperty(field)
        if !field.key.is_computed() && matches!(unwrap_ts_wrappers(&field.value),
            Expression::StringLiteral(_) | Expression::BooleanLiteral(_) | Expression::NumericLiteral(_) | Expression::NullLiteral(_))
    )).then(|| id.name.as_str())
}
