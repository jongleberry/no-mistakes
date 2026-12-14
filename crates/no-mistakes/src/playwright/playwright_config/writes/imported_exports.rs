use oxc_ast::{
    ast::{
        BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters,
        ModuleExportName, Program, Statement,
    },
    AstKind,
};
use oxc_span::Span;

pub(super) enum Exported<'a> {
    Function(&'a FormalParameters<'a>, Span),
    Local(&'a str),
    Reexport(String, String),
}

pub(super) fn find_export<'a>(program: &'a Program<'a>, export_name: &str) -> Option<Exported<'a>> {
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(decl) if !decl.export_kind().is_type() => {
                if let Some(found) = match_declaration(&decl.declaration, export_name) {
                    return Some(found);
                }
            }
            Statement::ExportNamedDeclaration(decl) if !decl.export_kind.is_type() => {
                for spec in &decl.specifiers {
                    if !spec.export_kind.is_type()
                        && crate::ast::module_export_name(&spec.exported) == export_name
                    {
                        return export_name_str(&spec.local).map(Exported::Local);
                    }
                }
            }
            Statement::ExportFromDeclaration(decl) if !decl.export_kind.is_type() => {
                for spec in &decl.specifiers {
                    if !spec.export_kind.is_type()
                        && crate::ast::module_export_name(&spec.exported) == export_name
                    {
                        return Some(Exported::Reexport(
                            crate::ast::js_literal(&decl.source).into_owned(),
                            crate::ast::module_export_name(&spec.local).into_owned(),
                        ));
                    }
                }
            }
            Statement::ExportDefaultDeclaration(export) if export_name == "default" => {
                return match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                        Some(Exported::Function(&func.params, func.span))
                    }
                    ExportDefaultDeclarationKind::ArrowFunctionExpression(arrow) => {
                        Some(Exported::Function(&arrow.params, arrow.span))
                    }
                    ExportDefaultDeclarationKind::FunctionExpression(func) => {
                        Some(Exported::Function(&func.params, func.span))
                    }
                    other => match other.as_expression().map(Expression::get_inner_expression) {
                        Some(Expression::Identifier(id)) => Some(Exported::Local(id.name.as_str())),
                        _ => None,
                    },
                };
            }
            _ => {}
        }
    }
    None
}

fn export_name_str<'a>(name: &'a ModuleExportName<'a>) -> Option<&'a str> {
    match name {
        ModuleExportName::IdentifierName(id) => Some(id.name.as_str()),
        ModuleExportName::IdentifierReference(id) => Some(id.name.as_str()),
        ModuleExportName::StringLiteral(lit) => lit.value.as_str(),
    }
}

fn match_declaration<'a>(decl: &'a Declaration<'a>, name: &str) -> Option<Exported<'a>> {
    match decl {
        Declaration::FunctionDeclaration(func)
            if func.id.as_ref().is_some_and(|id| id.name == name) =>
        {
            Some(Exported::Function(&func.params, func.span))
        }
        Declaration::VariableDeclaration(vars) => vars.declarations.iter().find_map(|d| {
            let BindingPattern::BindingIdentifier(id) = &d.id else {
                return None;
            };
            if id.name != name {
                return None;
            }
            match d.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) => {
                    Some(Exported::Function(&arrow.params, arrow.span))
                }
                Expression::FunctionExpression(func) => {
                    Some(Exported::Function(&func.params, func.span))
                }
                Expression::Identifier(local) => Some(Exported::Local(local.name.as_str())),
                _ => None,
            }
        }),
        _ => None,
    }
}

pub(super) fn resolve_local_export<'a>(
    semantic: &'a oxc_semantic::Semantic<'a>,
    local: &str,
) -> Option<Exported<'a>> {
    let scope = semantic.scoping();
    let symbol = scope.get_binding(scope.root_scope_id(), local.into())?;
    if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
        return None;
    }
    let decl = scope.symbol_declaration(symbol);
    let nodes = semantic.nodes();
    if let AstKind::ImportDeclaration(import) = nodes.parent_kind(decl) {
        let spec = crate::ast::js_literal(&import.source).into_owned();
        let orig = match nodes.kind(decl) {
            AstKind::ImportSpecifier(s) => s.imported.name().to_string(),
            AstKind::ImportDefaultSpecifier(_) => "default".to_string(),
            _ => return None,
        };
        return Some(Exported::Reexport(spec, orig));
    }
    match nodes.kind(decl) {
        AstKind::Function(func) => Some(Exported::Function(&func.params, func.span)),
        AstKind::VariableDeclarator(var) => match var.init.as_ref()?.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => {
                Some(Exported::Function(&arrow.params, arrow.span))
            }
            Expression::FunctionExpression(func) => {
                Some(Exported::Function(&func.params, func.span))
            }
            _ => None,
        },
        _ => None,
    }
}
