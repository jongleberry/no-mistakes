//! The fragment-shaped export scan: what an importer must not bind.

#[path = "fragment_scan/assignments.rs"]
mod assignments;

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
            let shaped = declarator
                .init
                .as_ref()
                .is_some_and(|init| may_be_fragment(visitor, init))
                || sql_statement_typed(declarator, &visitor.sql_statement_types);
            if !shaped {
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
    assignments::note_assignment_fragments(visitor, program);
}

/// Whether the expression is, holds or may be a fragment. Besides the shapes
/// [`holds_fragment`] knows, an object property, array element or conditional
/// arm may be an alias or call of an imported name, which the per-file scan
/// cannot follow and therefore must not bind either.
pub(in crate::embedded::walk) fn may_be_fragment(
    visitor: &ScopeVisitor<'_>,
    init: &oxc_ast::ast::Expression<'_>,
) -> bool {
    use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};
    if holds_fragment(
        init,
        false,
        &mut |shadowed| tag_shadowed(shadowed, visitor),
        visitor.functions.imported_sql_tags(),
    ) || imported_shape(visitor, init)
    {
        return true;
    }
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(init) {
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            let value = match property {
                ObjectPropertyKind::ObjectProperty(property) => Some(&property.value),
                ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                ObjectPropertyKind::MethodProperty(_) => None,
            };
            value.is_some_and(|value| may_be_fragment(visitor, value))
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            let value = match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                element => element.as_expression(),
            };
            value.is_some_and(|value| may_be_fragment(visitor, value))
        }),
        Expression::ConditionalExpression(conditional) => {
            may_be_fragment(visitor, &conditional.consequent)
                || may_be_fragment(visitor, &conditional.alternate)
        }
        Expression::LogicalExpression(logical) => {
            may_be_fragment(visitor, &logical.left) || may_be_fragment(visitor, &logical.right)
        }
        _ => false,
    }
}

/// An alias or a call of an imported name may stand for a fragment another
/// module wrote; the per-file scan cannot follow it, so the importer must not
/// bind the export either.
fn imported_shape(visitor: &ScopeVisitor<'_>, init: &oxc_ast::ast::Expression<'_>) -> bool {
    use oxc_ast::ast::Expression;
    let root = match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(init) {
        Expression::Identifier(ident) => Some(ident.name.as_str()),
        Expression::CallExpression(call) => {
            match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(ident) => Some(ident.name.as_str()),
                Expression::StaticMemberExpression(member) => {
                    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&member.object) {
                        Expression::Identifier(ident) => Some(ident.name.as_str()),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        Expression::StaticMemberExpression(member) => {
            match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&member.object) {
                Expression::Identifier(ident) => Some(ident.name.as_str()),
                _ => None,
            }
        }
        _ => None,
    };
    root.is_some_and(|name| {
        !visitor.shadowed_locally(name)
            && (visitor.imported_names.contains(name) || visitor.constant_namespaces.contains(name))
    })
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
