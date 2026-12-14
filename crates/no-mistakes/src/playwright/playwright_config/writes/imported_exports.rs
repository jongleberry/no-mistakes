use oxc_ast::{
    ast::{
        ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Declaration,
        ExportDefaultDeclarationKind, Expression, FormalParameters, Function, FunctionBody,
        ModuleExportName, Program, Statement,
    },
    AstKind,
};
use oxc_span::Span;

#[derive(Clone, Copy)]
pub(super) enum FuncBody<'a> {
    Block(&'a FunctionBody<'a>),
    Expr(&'a Expression<'a>),
}

#[derive(Clone, Copy)]
pub(super) struct FuncRef<'a> {
    pub(super) params: &'a FormalParameters<'a>,
    pub(super) body: Option<FuncBody<'a>>,
    pub(super) span: Span,
    pub(super) generator: bool,
}

impl<'a> FuncRef<'a> {
    pub(super) fn from_func(func: &'a Function<'a>) -> Self {
        Self {
            params: &func.params,
            body: func.body.as_deref().map(FuncBody::Block),
            span: func.span,
            generator: func.generator,
        }
    }

    pub(super) fn from_arrow(arrow: &'a ArrowFunctionExpression<'a>) -> Self {
        let body = match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Some(FuncBody::Block(body)),
            other => other.as_expression().map(FuncBody::Expr),
        };
        Self {
            params: &arrow.params,
            body,
            span: arrow.span,
            generator: false,
        }
    }
}

pub(super) enum Exported<'a> {
    Function(FuncRef<'a>),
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
                        if let Some(id) = &func.id {
                            Some(Exported::Local(id.name.as_str()))
                        } else {
                            Some(Exported::Function(FuncRef::from_func(func)))
                        }
                    }
                    ExportDefaultDeclarationKind::ArrowFunctionExpression(arrow) => {
                        Some(Exported::Function(FuncRef::from_arrow(arrow)))
                    }
                    ExportDefaultDeclarationKind::FunctionExpression(func) => {
                        Some(Exported::Function(FuncRef::from_func(func)))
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

// Route live named exports through their local binding so stability checks apply.
fn match_declaration<'a>(decl: &'a Declaration<'a>, name: &str) -> Option<Exported<'a>> {
    match decl {
        Declaration::FunctionDeclaration(func)
            if func.id.as_ref().is_some_and(|id| id.name == name) =>
        {
            Some(Exported::Local(func.id.as_ref()?.name.as_str()))
        }
        Declaration::VariableDeclaration(vars) => vars.declarations.iter().find_map(|d| {
            let BindingPattern::BindingIdentifier(id) = &d.id else {
                return None;
            };
            (id.name == name).then_some(Exported::Local(id.name.as_str()))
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
        AstKind::Function(func) => Some(Exported::Function(FuncRef::from_func(func))),
        AstKind::VariableDeclarator(var) => match var.init.as_ref()?.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => {
                Some(Exported::Function(FuncRef::from_arrow(arrow)))
            }
            Expression::FunctionExpression(func) => {
                Some(Exported::Function(FuncRef::from_func(func)))
            }
            Expression::Identifier(id) => Some(Exported::Local(id.name.as_str())),
            _ => None,
        },
        _ => None,
    }
}
