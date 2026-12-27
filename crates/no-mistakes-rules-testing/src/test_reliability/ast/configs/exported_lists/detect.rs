use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, CallExpression, Declaration, Expression,
    ImportDeclarationSpecifier, ModuleExportName, Program, Statement, VariableDeclaration,
};
use rustc_hash::FxHashSet;

use super::values;
mod mutation;

/// Fast check for an exported project, list, possible identity function,
/// alias to one, or mutate a binding imported from a re-exported module.
pub fn has_local_project_list_exports(program: &Program<'_>) -> bool {
    let mut imported = FxHashSet::default();
    let mut candidates = FxHashSet::default();
    let mut mut_names = FxHashSet::default();
    let mut has_reexport_from = false;
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                for spec in import.specifiers.iter().flatten() {
                    let local = match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(s)
                            if !s.import_kind.is_type() =>
                        {
                            Some(s.local.name.as_str())
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                            Some(s.local.name.as_str())
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                            Some(s.local.name.as_str())
                        }
                        _ => None,
                    };
                    if let Some(name) = local {
                        imported.insert(name);
                        candidates.insert(name);
                        mut_names.insert(name);
                    }
                }
            }
            Statement::VariableDeclaration(decl) => {
                track_var_decl(decl, &mut candidates, &mut mut_names);
            }
            Statement::ExportDeclaration(e) => {
                if matches!(&e.declaration, Declaration::FunctionDeclaration(f) if values::candidate(f))
                {
                    return true;
                }
                if let Declaration::VariableDeclaration(decl) = &e.declaration {
                    track_var_decl(decl, &mut candidates, &mut mut_names);
                }
            }
            Statement::ExportFromDeclaration(e) if !e.export_kind.is_type() => {
                has_reexport_from = true;
            }
            Statement::ExportAllDeclaration(e) if !e.export_kind.is_type() => {
                has_reexport_from = true;
            }
            _ => {}
        }
    }
    let exports_candidate = program.body.iter().any(|stmt| match stmt {
        Statement::ExportDefaultDeclaration(e)
            if matches!(
                &e.declaration,
                oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) if values::candidate(f)
            ) =>
        {
            true
        }
        Statement::ExportDefaultDeclaration(e) => e
            .declaration
            .as_expression()
            .is_some_and(|expr| is_candidate_value(expr, &candidates)),
        Statement::TSExportAssignment(e) => is_candidate_value(&e.expression, &candidates),
        Statement::ExportNamedDeclaration(e) if !e.export_kind.is_type() => {
            e.specifiers.iter().any(|s| {
                !s.export_kind.is_type()
                    && matches!(
                        &s.local,
                        ModuleExportName::IdentifierReference(id)
                            if candidates.contains(id.name.as_str())
                    )
            })
        }
        Statement::ExportDeclaration(e) => has_const_list_decl(&e.declaration, &candidates),
        Statement::ExpressionStatement(s) => {
            module_exports_rhs(&s.expression).is_some_and(|r| is_candidate_value(r, &candidates))
        }
        _ => false,
    });
    exports_candidate
        || (has_reexport_from && !imported.is_empty() && mutation::mutates_any(program, &mut_names))
}

fn track_var_decl<'a>(
    decl: &'a VariableDeclaration<'a>,
    candidates: &mut FxHashSet<&'a str>,
    mut_names: &mut FxHashSet<&'a str>,
) {
    let is_const = decl.kind.is_const();
    for binding in &decl.declarations {
        let Some(init) = binding.init.as_ref() else {
            continue;
        };
        match &binding.id {
            BindingPattern::BindingIdentifier(id) => {
                if is_const && is_candidate_value(init, candidates) {
                    candidates.insert(id.name.as_str());
                    mut_names.insert(id.name.as_str());
                } else if !is_const && is_origin_candidate(init, mut_names) {
                    mut_names.insert(id.name.as_str());
                }
            }
            BindingPattern::ObjectPattern(pat)
                if is_const && is_origin_candidate(init, candidates) =>
            {
                for prop in &pat.properties {
                    if let Some(id) = prop.value.get_binding_identifier() {
                        candidates.insert(id.name.as_str());
                        mut_names.insert(id.name.as_str());
                    }
                }
            }
            _ => {}
        }
    }
}

fn has_const_list_decl(declaration: &Declaration<'_>, candidates: &FxHashSet<&str>) -> bool {
    let Declaration::VariableDeclaration(decl) = declaration else {
        return false;
    };
    decl.kind.is_const()
        && decl.declarations.iter().any(|b| {
            b.id.is_binding_identifier()
                && b.init
                    .as_ref()
                    .is_some_and(|i| is_candidate_value(i, candidates))
        })
}

fn is_candidate_value(expr: &Expression<'_>, candidates: &FxHashSet<&str>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(_) => true,
        Expression::ObjectExpression(object) => values::project_candidate(object),
        Expression::ArrowFunctionExpression(a) => values::arrow_candidate(a),
        Expression::FunctionExpression(f) => values::candidate(f),
        Expression::ConditionalExpression(c) => {
            is_candidate_value(&c.consequent, candidates)
                && is_candidate_value(&c.alternate, candidates)
        }
        other => is_origin_candidate(other, candidates),
    }
}

fn is_origin_candidate(expr: &Expression<'_>, names: &FxHashSet<&str>) -> bool {
    let mut cur = unwrap_ts_wrappers(expr);
    while let Some(member) = cur.as_member_expression() {
        if member.static_property_name().is_none() {
            return false;
        }
        cur = unwrap_ts_wrappers(member.object());
    }
    match cur {
        Expression::Identifier(id) => names.contains(id.name.as_str()),
        Expression::CallExpression(call) => is_require_call(call),
        _ => false,
    }
}

fn is_require_call(call: &CallExpression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if id.name == "require")
        && matches!(call.arguments.as_slice(), [arg] if matches!(arg.as_expression(), Some(Expression::StringLiteral(_))))
}

fn module_exports_rhs<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let AssignmentTarget::StaticMemberExpression(m) = &assign.left else {
        return None;
    };
    (m.property.name == "exports"
        && matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id) if id.name == "module"))
    .then_some(&assign.right)
}
