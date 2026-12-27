use crate::server_routes_extract::extract::helpers::binding_name;
use oxc_ast::ast::{Declaration, Expression, ImportDeclarationSpecifier, Program, Statement};
use std::collections::{HashMap, HashSet};

// A local router facade hides the package name. Require both Koa middleware
// calls on the same instance before interpreting its constructor options.
pub(super) fn collect_local_routers(program: &Program<'_>, names: &mut HashSet<String>) {
    if !program.body.iter().any(
        |stmt| matches!(stmt, Statement::ImportDeclaration(import) if import.source.value == "koa"),
    ) {
        return;
    }
    let mut imports = HashSet::new();
    let mut constructors = HashMap::new();
    let mut routes = HashSet::new();
    let mut methods = HashSet::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) if import.source.value.starts_with('.') => {
                for spec in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) = spec {
                        imports.insert(spec.local.name.as_str());
                    }
                }
            }
            Statement::ExpressionStatement(stmt) => {
                let mut receiver = &stmt.expression;
                while let Expression::CallExpression(call) = receiver.get_inner_expression() {
                    let Expression::StaticMemberExpression(member) = &call.callee else {
                        break;
                    };
                    if member.property.name != "use" {
                        break;
                    }
                    receiver = &member.object;
                    for arg in &call.arguments {
                        let Some(Expression::CallExpression(inner)) = arg.as_expression() else {
                            continue;
                        };
                        let Expression::StaticMemberExpression(method) = &inner.callee else {
                            continue;
                        };
                        let Expression::Identifier(id) = &method.object else {
                            continue;
                        };
                        match method.property.name.as_str() {
                            "routes" => {
                                routes.insert(id.name.as_str());
                            }
                            "allowedMethods" => {
                                methods.insert(id.name.as_str());
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {
                let vars = match statement {
                    Statement::VariableDeclaration(vars) => vars,
                    Statement::ExportDeclaration(export) => {
                        let Declaration::VariableDeclaration(vars) = &export.declaration else {
                            continue;
                        };
                        vars
                    }
                    _ => continue,
                };
                for var in &vars.declarations {
                    let Some(Expression::NewExpression(new)) = &var.init else {
                        continue;
                    };
                    if let (Some(local), Expression::Identifier(id)) =
                        (binding_name(&var.id), &new.callee)
                    {
                        constructors.insert(local, id.name.as_str());
                    }
                }
            }
        }
    }
    for instance in routes.intersection(&methods) {
        if let Some(&constructor) = constructors.get(*instance) {
            if imports.contains(constructor) {
                names.insert(constructor.to_owned());
            }
        }
    }
}
