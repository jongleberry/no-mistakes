//! Bind loaders to lexical symbols. Only module bindings can forward exports.
use crate::codebase::ts_symbols::NamedImport;
use crate::react_traits::analyze::import_table::{ImportEntry, ImportTable};
use oxc_ast::{
    ast::{CallExpression, Expression, JSXElementName, Program},
    AstKind,
};
use oxc_semantic::{Scoping, SemanticBuilder, SymbolId};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub(crate) struct Loaders {
    scope: Option<Scoping>,
    pub(super) bindings: HashMap<SymbolId, ImportEntry>,
    pub(super) forwards: Vec<NamedImport>,
    pub(super) gaps: Vec<String>,
}

impl Loaders {
    /// A nested wrapper can hide an import or another wrapper of the same name.
    pub(crate) fn resolve(&self, name: &JSXElementName<'_>) -> (bool, Option<&ImportEntry>) {
        let Some(scope) = &self.scope else {
            return (true, None);
        };
        let Some(id) = name.get_identifier() else {
            return (true, None);
        };
        let symbol = scope.get_reference(id.reference_id()).symbol_id();
        let root = scope.get_root_binding(id.name) == symbol;
        (root, symbol.and_then(|s| self.bindings.get(&s)))
    }
}

pub(super) fn bindings(program: &Program<'_>, imports: &ImportTable, source: &str) -> Loaders {
    let mut result = Loaders::default();
    if !imports.values().any(|entry| {
        is_dynamic(entry)
            || (entry.module == Path::new("react")
                && (entry.exported_name == "lazy"
                    || (namespace(entry) && (source.contains("lazy") || source.contains('\\')))))
    }) {
        return result;
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    for node in semantic.nodes().iter() {
        let AstKind::VariableDeclarator(decl) = node.kind() else {
            continue;
        };
        let (Some(id), Some(Expression::CallExpression(call))) = (
            decl.id.get_binding_identifier(),
            decl.init.as_ref().map(Expression::get_inner_expression),
        ) else {
            continue;
        };
        let Some(dynamic) = factory(call, imports, scope) else {
            continue;
        };
        let symbol = id.symbol_id();
        let target = call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .and_then(|loader| super::loader::target(loader, dynamic))
            .filter(|_| !scope.symbol_is_mutated(symbol));
        let Some((module, exported_name)) = target else {
            result.gaps.push(format!(
                "Cannot determine which component {} loads at line {}",
                id.name,
                crate::codebase::ts_source::line_number(source, id.span.start)
            ));
            continue;
        };
        if scope.get_root_binding(id.name) == Some(symbol) {
            result.forwards.push(NamedImport {
                source: module.clone(),
                imported: exported_name.clone(),
                local: id.name.to_string(),
                line: crate::codebase::ts_source::line_number(source, id.span.start) as u32,
                is_type_only: false,
                is_require: false,
            });
        }
        result.bindings.insert(
            symbol,
            ImportEntry {
                module: module.into(),
                exported_name,
            },
        );
    }
    if !result.bindings.is_empty() {
        result.scope = Some(semantic.into_scoping());
    }
    result
}

fn is_dynamic(entry: &ImportEntry) -> bool {
    entry.module == Path::new("next/dynamic") && entry.exported_name == "default"
}

fn namespace(entry: &ImportEntry) -> bool {
    matches!(entry.exported_name.as_str(), "default" | "*")
}

/// True for next/dynamic, false for React.lazy.
fn factory(call: &CallExpression<'_>, imports: &ImportTable, scope: &Scoping) -> Option<bool> {
    let (id, member) = match call.callee.get_inner_expression() {
        Expression::Identifier(id) => (id, false),
        Expression::StaticMemberExpression(m) if m.property.name == "lazy" => {
            let Expression::Identifier(id) = m.object.get_inner_expression() else {
                return None;
            };
            (id, true)
        }
        _ => return None,
    };
    let entry = imports.get(id.name.as_str())?;
    let symbol = scope.get_reference(id.reference_id()).symbol_id()?;
    if scope.get_root_binding(id.name) != Some(symbol) {
        return None;
    }
    if !member && is_dynamic(entry) {
        return Some(true);
    }
    let lazy = if member {
        namespace(entry)
    } else {
        entry.exported_name == "lazy"
    };
    (entry.module == Path::new("react") && lazy).then_some(false)
}
