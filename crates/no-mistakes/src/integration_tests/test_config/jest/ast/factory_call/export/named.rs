use super::{
    cjs_exported_object, cjs_named_export_expr, resolve_callee_expr, shared, Callee, Declaration,
    Expression, Function, ObjectPropertyKind, Program, Statement,
};
use std::collections::BTreeMap;

pub(super) fn lookup_named_local<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    lookup_es_named_local(program, imported, bindings, fn_decls)
        .or_else(|| lookup_cjs_named_local(program, imported, bindings, fn_decls))
}

fn lookup_es_named_local<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    for statement in program.body.iter().rev() {
        let found = match statement {
            Statement::ExportDeclaration(export) => {
                lookup_export_declaration(&export.declaration, imported, bindings, fn_decls)
            }
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                lookup_export_specifiers(&export.specifiers, imported, bindings, fn_decls)
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

fn lookup_export_declaration<'a>(
    declaration: &'a Declaration<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    match declaration {
        Declaration::FunctionDeclaration(func)
            if func.id.as_ref().is_some_and(|id| id.name == imported) =>
        {
            Some(Callee::Function(func))
        }
        Declaration::VariableDeclaration(decl) => decl.declarations.iter().find_map(|d| {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &d.id else {
                return None;
            };
            (id.name == imported)
                .then_some(d.init.as_ref()?)
                .and_then(|init| resolve_callee_expr(init, bindings, fn_decls))
        }),
        _ => None,
    }
}

fn lookup_export_specifiers<'a>(
    specifiers: &'a oxc_allocator::Vec<'a, oxc_ast::ast::ExportSpecifier<'a>>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    specifiers.iter().find_map(|spec| {
        if spec.export_kind.is_type() || crate::ast::module_export_name(&spec.exported) != imported
        {
            return None;
        }
        let local = crate::ast::module_export_name(&spec.local);
        fn_decls
            .get(local.as_ref())
            .copied()
            .map(Callee::Function)
            .or_else(|| {
                bindings
                    .get(local.as_ref())
                    .and_then(|expr| resolve_callee_expr(expr, bindings, fn_decls))
            })
    })
}

fn lookup_cjs_named_local<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    if let Some(expr) = cjs_named_export_expr(program, imported) {
        if let Some(callee) = resolve_callee_expr(expr, bindings, fn_decls) {
            return Some(callee);
        }
    }
    let obj = cjs_exported_object(program, bindings)?;
    obj.properties
        .iter()
        .find_map(|prop| lookup_object_entry(prop, imported, bindings, fn_decls))
}

fn lookup_object_entry<'a>(
    prop: &'a ObjectPropertyKind<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    fn_decls: &BTreeMap<String, &'a Function<'a>>,
) -> Option<Callee<'a>> {
    match prop {
        ObjectPropertyKind::ObjectProperty(prop)
            if shared::property_key_name(&prop.key).as_deref() == Some(imported) =>
        {
            resolve_callee_expr(&prop.value, bindings, fn_decls)
        }
        ObjectPropertyKind::MethodProperty(method)
            if shared::property_key_name(&method.key).as_deref() == Some(imported) =>
        {
            Some(Callee::Function(&method.value))
        }
        _ => None,
    }
}
