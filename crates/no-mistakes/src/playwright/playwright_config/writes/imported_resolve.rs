use super::Writes;
use crate::codebase::ts_source::SourceStore;
use oxc_ast::{
    ast::{BindingPattern, Expression},
    AstKind,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(in super::super) struct ImportContext<'a> {
    pub(in super::super) path: &'a Path,
    pub(in super::super) sources: Option<&'a SourceStore>,
}

pub(super) fn imported_callee(
    writes: &Writes<'_, '_>,
    callee: &Expression<'_>,
) -> Option<(String, String)> {
    let (id, member_name) = match callee.get_inner_expression() {
        Expression::Identifier(id) => (id, None),
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(id) = member.object.get_inner_expression() else {
                return None;
            };
            (id, Some(member.property.name.as_str()))
        }
        _ => return None,
    };
    let symbol = writes.symbol(id)?;
    let scope = writes.semantic.scoping();
    if scope.symbol_is_mutated(symbol)
        || !scope.symbol_redeclarations(symbol).is_empty()
        || writes.invalid.contains_key(&symbol)
    {
        return None;
    }
    let declaration = scope.symbol_declaration(symbol);
    let nodes = writes.semantic.nodes();
    if let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) {
        let specifier = crate::ast::js_literal(&import.source).into_owned();
        let exported = match (nodes.kind(declaration), member_name) {
            (AstKind::ImportSpecifier(spec), None) => spec.imported.name().to_string(),
            (AstKind::ImportDefaultSpecifier(_), None) => "default".to_string(),
            (AstKind::ImportNamespaceSpecifier(_), Some(prop)) => prop.to_string(),
            _ => return None,
        };
        return Some((specifier, exported));
    }
    let AstKind::VariableDeclarator(decl) = nodes.kind(declaration) else {
        return None;
    };
    let Expression::CallExpression(call) = decl.init.as_ref()?.get_inner_expression() else {
        return None;
    };
    let source = call.common_js_require()?;
    if !matches!(&call.callee, Expression::Identifier(req) if writes.symbol(req).is_none()) {
        return None;
    }
    let specifier = crate::ast::js_literal(source).into_owned();
    match (&decl.id, member_name) {
        (BindingPattern::ObjectPattern(pattern), None) => pattern.properties.iter().find_map(|p| {
            let key = crate::ast::property_key_name(&p.key)?;
            p.value
                .get_binding_identifier()
                .is_some_and(|b| b.symbol_id.get() == Some(symbol))
                .then(|| (specifier.clone(), key.into_owned()))
        }),
        (BindingPattern::BindingIdentifier(_), Some(prop)) => Some((specifier, prop.to_string())),
        (BindingPattern::BindingIdentifier(_), None) => Some((specifier, "default".to_string())),
        _ => None,
    }
}

pub(super) fn resolve_relative_module(
    from: &Path,
    specifier: &str,
    sources: Option<&SourceStore>,
) -> Option<PathBuf> {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return None;
    }
    let parent = from.parent()?;
    let base = crate::codebase::ts_resolver::normalize_path(&parent.join(specifier));
    let mut candidates = vec![base.clone()];
    if let Some(ext) = base.extension().and_then(|e| e.to_str()) {
        let mapped: &[&str] = match ext {
            "js" => &["ts", "tsx"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            "jsx" => &["tsx"],
            _ => &[],
        };
        for replacement in mapped {
            candidates.push(base.with_extension(replacement));
        }
    }
    for ext in ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"] {
        let mut appended = base.clone().into_os_string();
        appended.push(".");
        appended.push(ext);
        candidates.push(PathBuf::from(appended));
    }
    let pkg = base.join("package.json");
    let has_pkg =
        sources.is_some_and(|store| store.inventory().id_for_path(&pkg).is_some()) || pkg.is_file();
    if !has_pkg {
        for ext in ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"] {
            candidates.push(base.join(format!("index.{ext}")));
        }
    }
    candidates.into_iter().find(|path| match sources {
        Some(store) => store.inventory().id_for_path(path).is_some(),
        None => path.is_file(),
    })
}
