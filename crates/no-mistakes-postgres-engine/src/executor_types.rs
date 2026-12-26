//! TypeScript executor aliases and the runtime references they may reach.
use crate::fx::{FxHashMap, FxHashSet};
use crate::sql_identifier_syntax::{span, Span};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, TSType, TSTypeName, VariableDeclaration};
use oxc_ast_visit::{walk, Visit};

pub mod possible;
pub mod runtime;
pub mod strict;
pub mod typed;

/// Parts that preserve a receiver's properties. Type arguments of arbitrary
/// wrappers (for example Array<Client>) do not describe the receiver itself.
pub(crate) fn parts<'t, 'a>(ty: &'t TSType<'a>) -> Option<&'t [TSType<'a>]> {
    match ty {
        TSType::TSIntersectionType(all) => Some(&all.types),
        TSType::TSParenthesizedType(group) => Some(std::slice::from_ref(&group.type_annotation)),
        TSType::TSTypeOperatorType(op)
            if op.operator == oxc_ast::ast::TSTypeOperatorOperator::Readonly =>
        {
            Some(std::slice::from_ref(&op.type_annotation))
        }
        TSType::TSTypeReference(reference) if matches!(&reference.type_name, TSTypeName::IdentifierReference(id) if id.name == "Readonly") =>
        {
            let args = &reference.type_arguments.as_ref()?.params;
            (args.len() == 1).then_some(args.as_slice())
        }
        _ => None,
    }
}

/// An override of a callable member needs its own executor proof.
pub(crate) fn data_fields(
    literal: &oxc_ast::ast::TSTypeLiteral<'_>,
    names: &[String],
    configured: impl Fn(&oxc_ast::ast::IdentifierReference<'_>) -> bool,
) -> bool {
    literal.members.iter().all(|member| {
        let oxc_ast::ast::TSSignature::TSPropertySignature(property) = member else {
            return false;
        };
        no_mistakes_ts_facts::ast::property_key_name(&property.key).is_some_and(|key| {
            if key != "query" && !names.iter().any(|name| name == &key) {
                return true;
            }
            let Some(annotation) = &property.type_annotation else {
                return false;
            };
            let TSType::TSTypeReference(reference) = &annotation.type_annotation else {
                return false;
            };
            matches!(&reference.type_name, TSTypeName::IdentifierReference(id) if configured(id))
        })
    })
}
