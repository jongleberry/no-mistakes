use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, Expression, FormalParameters,
    ImportDeclarationSpecifier, Program, Statement, VariableDeclaration,
};
use oxc_ast_visit::Visit;
use std::collections::HashSet;
use std::path::Path;

struct BindingCollector<'a, 'o>(&'o mut HashSet<&'a str>);

impl<'a> Visit<'a> for BindingCollector<'a, '_> {
    fn visit_binding_identifier(&mut self, ident: &BindingIdentifier<'a>) {
        self.0.insert(ident.name.as_str());
    }
}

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

pub(super) fn collect_value_imports<'a>(program: &'a Program<'a>) -> HashSet<&'a str> {
    let mut imports = HashSet::new();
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
                    imports.insert(named.local.name.as_str());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    imports.insert(default.local.name.as_str());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                    imports.insert(ns.local.name.as_str());
                }
                _ => {}
            }
        }
    }
    imports
}

pub(super) fn collect_param_names<'a>(params: &FormalParameters<'a>, out: &mut HashSet<&'a str>) {
    BindingCollector(out).visit_formal_parameters(params);
}

pub(super) fn collect_pattern_names<'a>(pattern: &BindingPattern<'a>, out: &mut HashSet<&'a str>) {
    BindingCollector(out).visit_binding_pattern(pattern);
}

pub(super) fn collect_var_decl_names<'a>(
    var_decl: &VariableDeclaration<'a>,
    out: &mut HashSet<&'a str>,
) {
    let mut collector = BindingCollector(out);
    for decl in &var_decl.declarations {
        collector.visit_binding_pattern(&decl.id);
    }
}

pub(super) fn collect_block_decls<'a>(stmts: &[Statement<'a>], out: &mut HashSet<&'a str>) {
    for stmt in stmts {
        let decl = match stmt {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            _ => stmt.as_declaration(),
        };
        match decl {
            Some(Declaration::VariableDeclaration(var_decl)) => {
                collect_var_decl_names(var_decl, out);
            }
            Some(Declaration::FunctionDeclaration(func)) => {
                if let Some(id) = &func.id {
                    out.insert(id.name.as_str());
                }
            }
            Some(Declaration::ClassDeclaration(class)) => {
                if let Some(id) = &class.id {
                    out.insert(id.name.as_str());
                }
            }
            _ => {}
        }
    }
}

pub(super) fn imported_property_var_decl<'a>(
    stmt: &'a Statement<'a>,
    imports: &HashSet<&'a str>,
    scopes: &[HashSet<&'a str>],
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
                .is_some_and(|init| is_static_imported_member_chain(init, imports, scopes))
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

fn is_static_imported_member_chain<'a>(
    mut expr: &Expression<'a>,
    imports: &HashSet<&'a str>,
    scopes: &[HashSet<&'a str>],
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
                let name = ident.name.as_str();
                return member_depth >= 1
                    && imports.contains(name)
                    && !scopes.iter().any(|scope| scope.contains(name));
            }
            _ => return false,
        }
    }
}
