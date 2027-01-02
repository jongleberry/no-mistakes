//! Bind loaders to lexical symbols. Only module bindings and default exports can forward exports.
use crate::codebase::ts_symbols::NamedImport;
use crate::react_traits::analyze::import_table::{ImportEntry, ImportTable};
use oxc_ast::{
    ast::{CallExpression, Expression, JSXElementName},
    AstKind,
};
use oxc_semantic::{Scoping, Semantic, SymbolId};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub(crate) struct Loaders<'a> {
    pub(crate) scope: Option<&'a Scoping>,
    pub(super) bindings: HashMap<SymbolId, ImportEntry>,
    pub(super) forwards: Vec<NamedImport>,
    pub(super) gaps: Vec<crate::codebase::ts_source::facts::react_analysis::usages::LoaderGap>,
}

impl Loaders<'_> {
    pub(crate) fn module_binding(&self, name: &str) -> Option<&ImportEntry> {
        self.bindings
            .get(&self.scope?.get_root_binding(name.into())?)
    }

    pub(crate) fn resolve(&self, name: &JSXElementName<'_>) -> Option<&ImportEntry> {
        let scope = self.scope?;
        let id = name.get_identifier()?;
        self.bindings
            .get(&scope.get_reference(id.reference_id()).symbol_id()?)
    }
}

pub(super) fn may_have_loaders(imports: &ImportTable, source: &str) -> bool {
    imports.values().any(|entry| {
        is_dynamic(entry)
            || (entry.module == Path::new("react")
                && (entry.exported_name == "lazy"
                    || (namespace(entry) && (source.contains("lazy") || source.contains('\\')))))
    })
}

pub(super) fn bindings<'a>(
    semantic: &'a Semantic<'_>,
    imports: &ImportTable,
    source: &str,
    file: &Path,
    locals: &HashMap<String, String>,
) -> Loaders<'a> {
    let mut result = Loaders::default();
    let scope = semantic.scoping();
    let context = super::gaps::Context {
        semantic,
        imports,
        locals,
    };
    let resolve_ref = |expr: &Expression<'_>| {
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
    };
    for node in semantic.nodes().iter() {
        let (call, span_start, local_symbol, wrapper_name) = match node.kind() {
            AstKind::VariableDeclarator(decl) => {
                let (Some(id), Some(Expression::CallExpression(call))) = (
                    decl.id.get_binding_identifier(),
                    decl.init.as_ref().map(Expression::get_inner_expression),
                ) else {
                    continue;
                };
                let w = locals
                    .get(id.name.as_str())
                    .cloned()
                    .unwrap_or_else(|| id.name.to_string());
                (call, id.span.start, Some((id.symbol_id(), id.name)), w)
            }
            AstKind::ExportDefaultDeclaration(export) => {
                let Some(Expression::CallExpression(call)) = export
                    .declaration
                    .as_expression()
                    .map(Expression::get_inner_expression)
                else {
                    continue;
                };
                (call, call.span.start, None, "default".to_string())
            }
            _ => continue,
        };
        let Some(dynamic) = factory(call, imports, scope) else {
            continue;
        };
        let Some(input) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            continue;
        };
        let mut selection = super::loader::select(input, dynamic, semantic, resolve_ref);
        let symbol = local_symbol.map(|(s, _)| s);
        if symbol.is_some_and(|s| {
            !scope.symbol_flags(s).is_const_variable()
                || semantic.symbol_references(s).any(|r| r.is_write())
        }) {
            selection.target = None;
            selection.uncertain = vec![input];
        }
        let line = crate::codebase::ts_source::line_number(source, span_start);
        if !selection.uncertain.is_empty() {
            let mut gap = context.evidence(&selection.uncertain, symbol);
            gap.wrapper = wrapper_name;
            gap.line = line;
            gap.fallback = selection.target.is_some();
            result.gaps.push(gap);
        }
        let Some((module, exported_name)) = selection.target else {
            continue;
        };
        let forward = match local_symbol {
            Some((s, n)) => (scope.get_root_binding(n) == Some(s)).then(|| n.to_string()),
            None => Some("default".to_string()),
        };
        if let Some(local) = forward {
            result.forwards.push(NamedImport {
                source: module.clone(),
                imported: exported_name.clone(),
                local,
                line: line as u32,
                is_type_only: false,
                is_require: false,
            });
        }
        if let Some(sym) = symbol {
            let entry = ImportEntry {
                module: module.into(),
                exported_name,
            };
            result.bindings.insert(sym, entry);
        }
    }
    if !result.bindings.is_empty() {
        result.scope = Some(scope);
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
