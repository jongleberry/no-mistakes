use crate::ast::{computed_property_name, module_export_name};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::written_binding_names;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, AssignmentTargetIdentifier, BindingPattern,
    ComputedMemberExpression, Declaration, Expression, IdentifierReference, ObjectExpression,
    Program, Statement, StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet};

type ExprMap<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(super) fn collect_bindings<'a>(program: &'a Program<'a>) -> (ExprMap<'a>, BTreeSet<String>) {
    let mut initial = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::FunctionDeclaration(func) => {
                if let (Some(_), Some(id)) = (&func.body, &func.id) {
                    duplicates.insert(id.name.to_string());
                }
                continue;
            }
            Statement::VariableDeclaration(decl) => Some(decl),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => Some(decl),
                _ => None,
            },
            _ => None,
        };
        for declarator in declaration.into_iter().flat_map(|d| &d.declarations) {
            if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                let name = id.name.to_string();
                let duplicate = declarator
                    .init
                    .as_ref()
                    .is_none_or(|init| initial.insert(name.clone(), init).is_some());
                if duplicate {
                    duplicates.insert(name);
                }
            }
        }
    }
    let mut written = written_binding_names(program, &initial);
    written.extend(duplicates);
    initial.retain(|name, _| !written.contains(name));
    (initial, written)
}

pub(super) fn default_export_object<'a>(
    program: &'a Program<'a>,
    bindings: &ExprMap<'a>,
    written: &BTreeSet<String>,
    allow_main_forms: bool,
) -> Option<&'a ObjectExpression<'a>> {
    let esm = esm_default_expr(program, bindings);
    let mut seen = BTreeSet::new();
    if !allow_main_forms {
        return esm.and_then(|expr| resolve_object(expr, bindings, written, &mut seen, false));
    }
    if let Some(expr) = esm {
        return (!has_cjs_touch(program, None))
            .then(|| resolve_object(expr, bindings, written, &mut seen, true))
            .flatten();
    }
    let mut cjs = program.body.iter().filter_map(top_level_module_exports);
    let (left_span, rhs) = cjs.next()?;
    (cjs.next().is_none() && !has_cjs_touch(program, Some(left_span)))
        .then(|| resolve_object(rhs, bindings, written, &mut seen, true))
        .flatten()
}

fn esm_default_expr<'a>(
    program: &'a Program<'a>,
    bindings: &ExprMap<'a>,
) -> Option<&'a Expression<'a>> {
    program.body.iter().find_map(|stmt| match stmt {
        Statement::ExportDefaultDeclaration(e) => e.declaration.as_expression(),
        Statement::ExportNamedDeclaration(e) if !e.export_kind.is_type() => {
            e.specifiers.iter().find_map(|spec| {
                (!spec.export_kind.is_type() && module_export_name(&spec.exported) == "default")
                    .then(|| {
                        bindings
                            .get(module_export_name(&spec.local).as_ref())
                            .copied()
                    })
                    .flatten()
            })
        }
        _ => None,
    })
}

fn resolve_object<'a>(
    expr: &'a Expression<'a>,
    bindings: &ExprMap<'a>,
    written: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
    allow_wrappers: bool,
) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(id) if seen.insert(id.name.to_string()) => {
            let resolved = bindings
                .get(id.name.as_str())
                .and_then(|bound| resolve_object(bound, bindings, written, seen, allow_wrappers));
            seen.remove(id.name.as_str());
            resolved
        }
        Expression::CallExpression(call)
            if allow_wrappers
                && call.arguments.len() == 1
                && is_identity_wrapper(&call.callee, bindings, written) =>
        {
            resolve_object(
                call.arguments[0].as_expression()?,
                bindings,
                written,
                seen,
                true,
            )
        }
        _ => None,
    }
}

fn is_identity_wrapper(
    callee: &Expression<'_>,
    bindings: &ExprMap<'_>,
    written: &BTreeSet<String>,
) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => {
            matches!(id.name.as_str(), "defineMain" | "defineConfig")
                && !bindings.contains_key(id.name.as_str())
                && !written.contains(id.name.as_str())
        }
        Expression::StaticMemberExpression(member) => {
            matches!(member.property.name.as_str(), "defineMain" | "defineConfig")
        }
        _ => false,
    }
}

fn top_level_module_exports<'a>(stmt: &'a Statement<'a>) -> Option<(Span, &'a Expression<'a>)> {
    let Statement::ExpressionStatement(stmt) = stmt else {
        return None;
    };
    let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(&stmt.expression) else {
        return None;
    };
    let is_target = assign.operator == AssignmentOperator::Assign
        && match &assign.left {
            AssignmentTarget::StaticMemberExpression(m) => is_module_exports_static(m),
            AssignmentTarget::ComputedMemberExpression(m) => is_module_exports_computed(m),
            _ => false,
        };
    is_target.then_some((assign.left.span(), &assign.right))
}

fn is_module_ident(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id) if id.name == "module")
}
fn is_module_exports_static(m: &StaticMemberExpression<'_>) -> bool {
    is_module_ident(&m.object) && m.property.name == "exports"
}
fn is_module_exports_computed(m: &ComputedMemberExpression<'_>) -> bool {
    is_module_ident(&m.object) && computed_property_name(m).as_deref() == Some("exports")
}

fn has_cjs_touch(program: &Program<'_>, allowed_left: Option<Span>) -> bool {
    struct Visitor(Option<Span>, bool);
    impl<'a> Visit<'a> for Visitor {
        fn visit_static_member_expression(&mut self, expr: &StaticMemberExpression<'a>) {
            if is_module_exports_static(expr) {
                self.1 |= Some(expr.span) != self.0;
            } else {
                walk::walk_static_member_expression(self, expr);
            }
        }
        fn visit_computed_member_expression(&mut self, expr: &ComputedMemberExpression<'a>) {
            if is_module_exports_computed(expr) {
                self.1 |= Some(expr.span) != self.0;
            } else {
                walk::walk_computed_member_expression(self, expr);
            }
        }
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            self.1 |= id.name == "exports";
        }
        fn visit_assignment_target_identifier(&mut self, id: &AssignmentTargetIdentifier<'a>) {
            self.1 |= matches!(id.name.as_str(), "exports" | "module");
        }
    }
    let mut visitor = Visitor(allowed_left, false);
    visitor.visit_program(program);
    visitor.1
}
