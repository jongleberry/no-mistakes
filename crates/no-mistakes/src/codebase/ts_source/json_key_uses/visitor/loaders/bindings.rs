use super::{first_arg_module_path, static_property_name, LoaderOrigin};
use oxc_ast::{
    ast::{
        BindingPattern, CallExpression, ChainElement, ChainExpression, Expression,
        TSImportEqualsDeclaration, TSModuleReference, VariableDeclarator,
    },
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;
use std::borrow::Cow;
use std::collections::HashMap;

pub(super) enum Step<'a> {
    Cache(SymbolId),
    Member(Cow<'a, str>),
    Call(bool),
}

pub(super) enum SymbolSource<'a> {
    Known(LoaderOrigin),
    Alias(&'a Expression<'a>, bool),
}

pub(super) fn apply_step(
    bindings: &mut HashMap<SymbolId, Option<LoaderOrigin>>,
    origin: Option<LoaderOrigin>,
    step: Step<'_>,
) -> Option<LoaderOrigin> {
    match step {
        Step::Cache(symbol) => {
            bindings.insert(symbol, origin);
            origin
        }
        Step::Member(property) => apply_member(origin, property.as_ref()),
        Step::Call(is_module_arg) => match origin {
            Some(LoaderOrigin::Factory) => Some(LoaderOrigin::Loader),
            Some(LoaderOrigin::Loader) if is_module_arg => Some(LoaderOrigin::ModuleNamespace),
            _ => None,
        },
    }
}

pub(super) fn apply_member(origin: Option<LoaderOrigin>, property: &str) -> Option<LoaderOrigin> {
    match (origin, property) {
        (Some(LoaderOrigin::ModuleObject), "require") => Some(LoaderOrigin::Loader),
        (Some(LoaderOrigin::ModuleNamespace), "createRequire") => Some(LoaderOrigin::Factory),
        (Some(LoaderOrigin::Loader), "main") => Some(LoaderOrigin::ModuleObject),
        _ => None,
    }
}

pub(super) fn is_module_object_global(name: &str) -> bool {
    matches!(name, "module" | "globalThis" | "global" | "window" | "self")
}

pub(in super::super) fn is_node_module_specifier(specifier: &str) -> bool {
    matches!(specifier, "node:module" | "module")
}

pub(super) fn is_node_module_call_arg(call: &CallExpression<'_>) -> bool {
    first_arg_module_path(call).is_some_and(|spec| is_node_module_specifier(&spec))
}

pub(super) fn symbol_source<'a>(
    semantic: &Semantic<'a>,
    symbol: SymbolId,
) -> Option<SymbolSource<'a>> {
    let declaration = semantic.scoping().symbol_declaration(symbol);
    match semantic.nodes().kind(declaration) {
        AstKind::ImportSpecifier(_)
        | AstKind::ImportDefaultSpecifier(_)
        | AstKind::ImportNamespaceSpecifier(_) => import_specifier_source(semantic, declaration),
        AstKind::TSImportEqualsDeclaration(import) => import_equals_source(import),
        AstKind::VariableDeclarator(variable) => variable_source(variable, symbol),
        _ => None,
    }
}

fn import_specifier_source<'a>(
    semantic: &Semantic<'a>,
    declaration: oxc_semantic::NodeId,
) -> Option<SymbolSource<'a>> {
    let imported = match semantic.nodes().kind(declaration) {
        AstKind::ImportSpecifier(specifier) if !specifier.import_kind.is_type() => {
            (specifier.imported.name().as_str() == "createRequire").then_some(LoaderOrigin::Factory)
        }
        AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
            Some(LoaderOrigin::ModuleNamespace)
        }
        _ => None,
    }?;
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration) else {
        return None;
    };
    (!import.import_kind.is_type()
        && is_node_module_specifier(no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref()))
    .then_some(SymbolSource::Known(imported))
}

fn import_equals_source<'a>(import: &TSImportEqualsDeclaration<'a>) -> Option<SymbolSource<'a>> {
    if import.import_kind.is_type() {
        return None;
    }
    let TSModuleReference::ExternalModuleReference(ext) = &import.module_reference else {
        return None;
    };
    let spec = no_mistakes_ts_facts::ast::js_literal(&ext.expression);
    is_node_module_specifier(spec.as_ref())
        .then_some(SymbolSource::Known(LoaderOrigin::ModuleNamespace))
}

fn variable_source<'a>(
    variable: &'a VariableDeclarator<'a>,
    symbol: SymbolId,
) -> Option<SymbolSource<'a>> {
    let init = variable.init.as_ref()?;
    match &variable.id {
        BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol) => {
            Some(SymbolSource::Alias(init, false))
        }
        BindingPattern::ObjectPattern(pattern) => pattern.properties.iter().find_map(|property| {
            let BindingPattern::BindingIdentifier(id) = &property.value else {
                return None;
            };
            (id.symbol_id.get() == Some(symbol)
                && !property.key.is_computed()
                && no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref()
                    == Some("createRequire"))
            .then_some(SymbolSource::Alias(init, true))
        }),
        _ => None,
    }
}

pub(super) fn chain_step<'s, 'a>(
    semantic: &Semantic<'a>,
    chain: &'s ChainExpression<'a>,
) -> Option<(Step<'a>, &'s Expression<'a>)> {
    match &chain.expression {
        ChainElement::CallExpression(call) => {
            Some((Step::Call(is_node_module_call_arg(call)), &call.callee))
        }
        ChainElement::StaticMemberExpression(member) => Some((
            Step::Member(member.property.name.as_str().into()),
            &member.object,
        )),
        ChainElement::ComputedMemberExpression(member) => Some((
            Step::Member(static_property_name(semantic, &member.expression)?.into()),
            &member.object,
        )),
        _ => None,
    }
}

pub(in super::super) fn member_parts<'s, 'a>(
    semantic: &Semantic<'a>,
    expression: &'s Expression<'a>,
) -> Option<(&'s Expression<'a>, Cow<'a, str>)> {
    match expression {
        Expression::StaticMemberExpression(member) => {
            Some((&member.object, member.property.name.as_str().into()))
        }
        Expression::ComputedMemberExpression(member) => Some((
            &member.object,
            static_property_name(semantic, &member.expression)?.into(),
        )),
        _ => None,
    }
}
