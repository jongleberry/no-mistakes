const SYNC_VALUE_METHODS: &[&str] = &[
    // String methods
    "trim",
    "trimStart",
    "trimEnd",
    "toLowerCase",
    "toUpperCase",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "startsWith",
    "endsWith",
    "includes",
    "split",
    "slice",
    "substring",
    "replace",
    "replaceAll",
    "padStart",
    "padEnd",
    "repeat",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "indexOf",
    "lastIndexOf",
    "localeCompare",
    "normalize",
    "match",
    "matchAll",
    "search",
    // Primitive / Number / Date methods
    "toString",
    "valueOf",
    "toFixed",
    "toPrecision",
    "toExponential",
    "toLocaleString",
    "toISOString",
    "toUTCString",
    "toDateString",
    "toTimeString",
    "getTime",
    // Non-forEach Array methods
    "join",
    "concat",
    "flat",
    "map",
    "flatMap",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "some",
    "every",
    "reduce",
    "reduceRight",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "at",
];

pub(super) fn is_sync_value_method(name: &str) -> bool {
    SYNC_VALUE_METHODS.contains(&name)
}

use super::{CallbackParamFinder, FxHashSet, Semantic, SymbolId};
use oxc_ast::{
    ast::{BindingPattern, Expression, FormalParameters, TSType},
    AstKind,
};

pub(super) fn value_parameters(
    params: &FormalParameters<'_>,
    semantic: &Semantic<'_>,
) -> FxHashSet<SymbolId> {
    let nodes = semantic.nodes();
    let function = nodes.parent_id(params.node_id());
    let mapper = matches!(nodes.parent_kind(function), AstKind::CallExpression(call)
        if matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
            if crate::test_flow::containers::is_collection_method(member.property.name.as_str()) && maps_data(&member.object, semantic)));
    params
        .items
        .iter()
        .filter_map(|param| {
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            let annotation = param.type_annotation.as_deref();
            if super::formatter::primitive(annotation)
                || matches!(
                    annotation.map(|ty| &ty.type_annotation),
                    Some(TSType::TSArrayType(_))
                )
                || (mapper && annotation.is_none())
            {
                id.symbol_id.get()
            } else {
                None
            }
        })
        .collect()
}

impl CallbackParamFinder<'_, '_> {
    // A page object can implement find, trim, or any other value method.
    // A local alias without value provenance must stay conservative.
    pub(super) fn value_receiver(&self, receiver: &Expression<'_>) -> bool {
        let mut expr = receiver.get_inner_expression();
        loop {
            expr = match expr {
                Expression::Identifier(id) => return self.ident_in(id, &self.value_params),
                Expression::ArrayExpression(_) => return true,
                Expression::StaticMemberExpression(member) => &member.object,
                Expression::ComputedMemberExpression(member) => &member.object,
                Expression::CallExpression(call) if super::builtins::is_sync_builtin_call(call, self.semantic) && matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member) if matches!(member.property.name.as_str(), "of" | "from" | "values" | "entries" | "keys")) => return true,
                Expression::CallExpression(call) => &call.callee,
                _ => return false,
            }
            .get_inner_expression();
        }
    }
}

// An unannotated mapper receives elements, which may themselves be page
// objects. Only infer data from a declared array of plain values.
fn maps_data(receiver: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    let Expression::Identifier(id) = receiver.get_inner_expression() else {
        return false;
    };
    let Some(symbol) = id
        .reference_id
        .get()
        .and_then(|id| semantic.scoping().get_reference(id).symbol_id())
    else {
        return false;
    };
    let AstKind::VariableDeclarator(decl) = semantic.symbol_declaration(symbol).kind() else {
        return false;
    };
    let Some(annotation) = &decl.type_annotation else {
        return false;
    };
    match &annotation.type_annotation {
        TSType::TSArrayType(array) => plain_data(&array.element_type),
        TSType::TSTypeReference(reference)
            if matches!(&reference.type_name,
            oxc_ast::ast::TSTypeName::IdentifierReference(name) if name.name == "Array") =>
        {
            reference
                .type_arguments
                .as_ref()
                .is_some_and(|args| matches!(args.params.as_slice(), [item] if plain_data(item)))
        }
        _ => false,
    }
}

fn plain_data(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSStringKeyword(_) | TSType::TSNumberKeyword(_) | TSType::TSBooleanKeyword(_) => {
            true
        }
        TSType::TSArrayType(array) => plain_data(&array.element_type),
        TSType::TSTypeLiteral(record) => record.members.iter().all(|item| {
            matches!(item,
            oxc_ast::ast::TSSignature::TSPropertySignature(field)
                if field.type_annotation.as_ref().is_some_and(|ty| plain_data(&ty.type_annotation)))
        }),
        _ => false,
    }
}
