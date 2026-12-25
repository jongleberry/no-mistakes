use super::env::{ConstDecl, ConstId};
use crate::fx::{fx_map, FxHashMap};
use no_mistakes_ts_facts::ast::{for_each_bound_identifier, module_export_name};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Declaration, ExportDefaultDeclarationKind, Function,
    ImportDeclarationSpecifier, Statement, StaticBlock, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Const(ConstId),
    Opaque,
}

pub(super) struct Scope<'a> {
    pub(super) bindings: FxHashMap<&'a str, Binding>,
}

impl<'a> Scope<'a> {
    pub(super) fn new() -> Self {
        Self { bindings: fx_map() }
    }

    pub(super) fn insert_opaque(&mut self, name: &'a str) {
        self.bindings.insert(name, Binding::Opaque);
    }
}

pub(super) fn collect_block_lexicals<'a>(
    stmts: &[Statement<'a>],
    scope: &mut Scope<'a>,
    const_decls: &mut Vec<ConstDecl>,
) {
    let mut local_exports: Vec<String> = Vec::new();
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(v) if v.kind != VariableDeclarationKind::Var => {
                register_lexical_var_decl(v, false, scope, const_decls);
            }
            Statement::FunctionDeclaration(f) => register_opt_id(f.id.as_ref(), scope),
            Statement::ClassDeclaration(c) => register_opt_id(c.id.as_ref(), scope),
            Statement::TSEnumDeclaration(e) => scope.insert_opaque(e.id.name.as_str()),
            Statement::TSImportEqualsDeclaration(i) if !i.import_kind.is_type() => {
                scope.insert_opaque(i.id.name.as_str());
            }
            Statement::ImportDeclaration(imp) if !imp.import_kind.is_type() => {
                register_import_specifiers(imp.specifiers.as_deref().map(|v| &**v), scope);
            }
            Statement::ExportDeclaration(exp) => {
                register_exported_decl(&exp.declaration, scope, const_decls);
            }
            Statement::ExportNamedDeclaration(exp) if !exp.export_kind.is_type() => {
                for spec in &exp.specifiers {
                    if !spec.export_kind.is_type() {
                        local_exports.push(module_export_name(&spec.local).into_owned());
                    }
                }
            }
            Statement::ExportDefaultDeclaration(exp) => match &exp.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    register_opt_id(f.id.as_ref(), scope);
                }
                ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                    register_opt_id(c.id.as_ref(), scope);
                }
                _ => {}
            },
            _ => {}
        }
    }
    for exported in &local_exports {
        if let Some(Binding::Const(id)) = scope.bindings.get(exported.as_str()) {
            const_decls[id.0 as usize].exported = true;
        }
    }
}

fn register_opt_id<'a>(id: Option<&oxc_ast::ast::BindingIdentifier<'a>>, scope: &mut Scope<'a>) {
    if let Some(id) = id {
        scope.insert_opaque(id.name.as_str());
    }
}

fn register_import_specifiers<'a>(
    specs: Option<&[ImportDeclarationSpecifier<'a>]>,
    scope: &mut Scope<'a>,
) {
    for spec in specs.into_iter().flatten() {
        match spec {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                scope.insert_opaque(s.local.name.as_str());
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                scope.insert_opaque(s.local.name.as_str());
            }
            ImportDeclarationSpecifier::ImportSpecifier(s) if !s.import_kind.is_type() => {
                scope.insert_opaque(s.local.name.as_str());
            }
            _ => {}
        }
    }
}

fn register_exported_decl<'a>(
    decl: &Declaration<'a>,
    scope: &mut Scope<'a>,
    const_decls: &mut Vec<ConstDecl>,
) {
    match decl {
        Declaration::VariableDeclaration(v) if v.kind != VariableDeclarationKind::Var => {
            register_lexical_var_decl(v, true, scope, const_decls);
        }
        Declaration::FunctionDeclaration(f) => register_opt_id(f.id.as_ref(), scope),
        Declaration::ClassDeclaration(c) => register_opt_id(c.id.as_ref(), scope),
        Declaration::TSEnumDeclaration(e) => scope.insert_opaque(e.id.name.as_str()),
        Declaration::TSImportEqualsDeclaration(i) if !i.import_kind.is_type() => {
            scope.insert_opaque(i.id.name.as_str());
        }
        _ => {}
    }
}

pub(super) fn register_lexical_var_decl<'a>(
    decl: &VariableDeclaration<'a>,
    exported: bool,
    scope: &mut Scope<'a>,
    const_decls: &mut Vec<ConstDecl>,
) {
    let is_const = decl.kind == VariableDeclarationKind::Const && !decl.declare;
    for declarator in &decl.declarations {
        if is_const {
            if let (BindingPattern::BindingIdentifier(id), Some(_)) =
                (&declarator.id, &declarator.init)
            {
                let const_id = ConstId(const_decls.len() as u32);
                const_decls.push(ConstDecl {
                    decl_span: declarator.span.start,
                    exported,
                    ref_count: 0,
                    safe_ref_count: 0,
                });
                scope
                    .bindings
                    .insert(id.name.as_str(), Binding::Const(const_id));
                continue;
            }
        }
        register_pattern_opaque(&declarator.id, scope);
    }
}

pub(super) fn register_pattern_opaque<'a>(pattern: &BindingPattern<'a>, scope: &mut Scope<'a>) {
    for_each_bound_identifier(pattern, &mut |ident| {
        scope.insert_opaque(ident.name.as_str());
    });
}

pub(super) fn collect_hoisted_vars<'a>(stmts: &[Statement<'a>], scope: &mut Scope<'a>) {
    let mut hoister = VarHoister(scope);
    for stmt in stmts {
        hoister.visit_statement(stmt);
    }
}

struct VarHoister<'a, 's>(&'s mut Scope<'a>);

impl<'a> Visit<'a> for VarHoister<'a, '_> {
    fn visit_variable_declaration(&mut self, v: &VariableDeclaration<'a>) {
        if v.kind == VariableDeclarationKind::Var {
            for decl in &v.declarations {
                register_pattern_opaque(&decl.id, self.0);
            }
        }
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
}
