use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, Expression, IdentifierReference,
    ImportDeclarationSpecifier, Program, Statement, VariableDeclaration,
};
use oxc_semantic::{Semantic, SymbolId};
use rustc_hash::FxHashSet;
use std::path::Path;

pub(super) fn is_ts_or_js_source(path: &Path) -> bool {
    let ext = path.extension().and_then(|ext| ext.to_str());
    let supported = matches!(
        ext,
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
    );
    if !supported {
        return false;
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    !(name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts"))
}

pub(super) fn collect_value_import_bindings<'a>(
    program: &'a Program<'a>,
) -> Vec<&'a BindingIdentifier<'a>> {
    let mut imports = Vec::new();
    for stmt in &program.body {
        let Statement::ImportDeclaration(decl) = stmt else {
            continue;
        };
        if decl.import_kind.is_type() {
            continue;
        }
        let Some(specifiers) = &decl.specifiers else {
            continue;
        };
        for spec in specifiers {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(named)
                    if !named.import_kind.is_type() =>
                {
                    imports.push(&named.local);
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    imports.push(&default.local);
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                    imports.push(&ns.local);
                }
                _ => {}
            }
        }
    }
    imports
}

pub(super) fn imported_property_var_decl<'a>(
    stmt: &'a Statement<'a>,
    semantic: &Semantic<'a>,
    imports: &FxHashSet<SymbolId>,
) -> Option<&'a VariableDeclaration<'a>> {
    let decl = match stmt {
        Statement::ExportDeclaration(export) => &export.declaration,
        _ => stmt.as_declaration()?,
    };
    let Declaration::VariableDeclaration(var_decl) = decl else {
        return None;
    };
    if var_decl.declare || var_decl.declarations.is_empty() {
        return None;
    }
    let all_imported_props = var_decl.declarations.iter().all(|d| {
        matches!(d.id, BindingPattern::BindingIdentifier(_))
            && d.init
                .as_ref()
                .is_some_and(|init| is_static_imported_member_chain(init, semantic, imports))
    });
    all_imported_props.then_some(var_decl.as_ref())
}

fn unwrap_transparent_expr<'a, 'b>(mut expr: &'b Expression<'a>) -> &'b Expression<'a> {
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}

fn is_value_import_root(
    ident: &IdentifierReference<'_>,
    semantic: &Semantic<'_>,
    imports: &FxHashSet<SymbolId>,
) -> bool {
    let scoping = semantic.scoping();
    ident
        .reference_id
        .get()
        .and_then(|reference| scoping.get_reference(reference).symbol_id())
        .is_some_and(|symbol| imports.contains(&symbol))
}

fn is_static_imported_member_chain<'a>(
    mut expr: &Expression<'a>,
    semantic: &Semantic<'a>,
    imports: &FxHashSet<SymbolId>,
) -> bool {
    let mut member_depth = 0usize;
    loop {
        expr = unwrap_transparent_expr(expr);
        match expr {
            Expression::StaticMemberExpression(member) if !member.optional => {
                member_depth += 1;
                expr = &member.object;
            }
            Expression::ComputedMemberExpression(member)
                if !member.optional
                    && matches!(
                        &member.expression,
                        Expression::StringLiteral(_) | Expression::NumericLiteral(_)
                    ) =>
            {
                member_depth += 1;
                expr = &member.object;
            }
            Expression::Identifier(ident) => {
                return member_depth >= 1 && is_value_import_root(ident, semantic, imports);
            }
            _ => return false,
        }
    }
}
