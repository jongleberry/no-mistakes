//! TypeScript executor aliases and the runtime references they may reach.
use crate::fx::{FxHashMap, FxHashSet};
use crate::sql_identifier_syntax::{span, Span};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, TSType, TSTypeName, VariableDeclaration};
use oxc_ast_visit::{walk, Visit};

mod opaque;
pub(crate) use opaque::OpaqueAliases;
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
