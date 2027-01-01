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
    pub(super) gaps: Vec<crate::codebase::ts_source::facts::react_analysis::usages::LoaderGap>,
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

pub(super) fn bindings(
    program: &Program<'_>,
    imports: &ImportTable,
    source: &str,
    file: &Path,
    locals: &HashMap<String, String>,
) -> Loaders {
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
    let context = super::gaps::Context {
        semantic: &semantic,
        imports,
        locals,
    };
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
        let Some(input) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            continue;
        };
        let mut selection = super::loader::select(input, dynamic, &semantic, |expr| {
            let Expression::Identifier(value) = expr else {
                return None;
            };
            let binding = scope.get_reference(value.reference_id()).symbol_id()?;
            if scope.get_root_binding(value.name) != Some(binding) {
                return None;
            }
            if let Some(import) = imports.get(value.name.as_str()) {
                return Some((
                    import.module.to_str()?.to_string(),
                    import.exported_name.clone(),
                ));
            }
            let name = locals
                .get(value.name.as_str())
                .map_or(value.name.as_str(), String::as_str);
            Some((file.to_str()?.to_string(), name.to_string()))
        });
        if !scope.symbol_flags(symbol).is_const_variable()
            || semantic.symbol_references(symbol).any(|r| r.is_write())
        {
            selection.target = None;
            selection.uncertain = Some(input);
        }
        if let Some(expr) = selection.uncertain {
            let mut gap = context.evidence(expr, symbol);
            gap.wrapper = locals
                .get(id.name.as_str())
                .cloned()
                .unwrap_or_else(|| id.name.to_string());
            gap.line = crate::codebase::ts_source::line_number(source, id.span.start);
            gap.fallback = selection.target.is_some();
            result.gaps.push(gap);
        }
        let Some((module, exported_name)) = selection.target else {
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
