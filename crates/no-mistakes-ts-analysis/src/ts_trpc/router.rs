use oxc_ast::ast::{
    Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Program,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrpcRouterFacts {
    pub procedures: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouterModule {
    pub aliases: std::collections::BTreeMap<String, String>,
    pub clients: Vec<String>,
    pub bindings: std::collections::BTreeMap<String, RouterShape>,
    pub roots: Vec<RouterShape>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouterShape {
    pub owner: Option<String>,
    pub procedures: Vec<String>,
    pub references: Vec<(String, String)>,
}

pub fn extract_trpc_router_from_program(program: &Program<'_>) -> TrpcRouterFacts {
    let mut procedures: Vec<_> = extract_module(program)
        .roots
        .into_iter()
        .flat_map(|shape| shape.procedures)
        .collect();
    procedures.sort();
    procedures.dedup();
    TrpcRouterFacts { procedures }
}

pub fn extract_module(program: &Program<'_>) -> RouterModule {
    extract_scoped_module(program, None)
}

pub fn extract_scoped_module(program: &Program<'_>, scope: Option<&Scoping>) -> RouterModule {
    let mut visitor = RouterVisitor {
        scope,
        module: RouterModule::default(),
    };
    visitor.visit_program(program);
    visitor.module
}

struct RouterVisitor<'s> {
    scope: Option<&'s Scoping>,
    module: RouterModule,
}

impl<'a> Visit<'a> for RouterVisitor<'_> {
    fn visit_variable_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        if decl.kind == oxc_ast::ast::VariableDeclarationKind::Const {
            for item in &decl.declarations {
                if let (Some(name), Some(Expression::Identifier(target))) = (
                    item.id.get_binding_identifier(),
                    item.init.as_ref().map(Expression::get_inner_expression),
                ) {
                    self.module.aliases.insert(
                        super::binding_key(self.scope, name.name.as_str(), name.symbol_id.get()),
                        super::reference_key(self.scope, target),
                    );
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let (Some(name), Some(value)) = (decl.id.get_binding_identifier(), &decl.init) {
            let name = super::binding_key(self.scope, name.name.as_str(), name.symbol_id.get());
            let mut shape = RouterShape::default();
            let value = value.get_inner_expression();
            if let Expression::CallExpression(call) = value {
                if matches!(&call.callee, Expression::Identifier(id) if matches!(id.name.as_str(), "createTRPCReact" | "createTRPCClient" | "createTRPCProxyClient" | "createTRPCNext"))
                {
                    self.module.clients.push(name.clone());
                }
                if collect_router(self.scope, call, "", &mut shape) {
                    shape.owner = Some(name.clone());
                    self.module.roots.push(shape.clone());
                }
            } else {
                collect_value(self.scope, value, "", &mut shape);
            }
            if !shape.procedures.is_empty() || !shape.references.is_empty() {
                self.module.bindings.insert(name, shape);
            } else {
                self.visit_expression(value);
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let mut shape = RouterShape::default();
        if collect_router(self.scope, call, "", &mut shape) {
            self.module.roots.push(shape);
        } else {
            walk::walk_call_expression(self, call);
        }
    }
}

fn collect_router(
    scope: Option<&Scoping>,
    call: &CallExpression<'_>,
    prefix: &str,
    out: &mut RouterShape,
) -> bool {
    let merge = match &call.callee {
        Expression::Identifier(id) => id.name == "mergeRouters",
        Expression::StaticMemberExpression(member) => member.property.name == "mergeRouters",
        _ => false,
    };
    if !merge && !is_router_callee(&call.callee) {
        return false;
    }
    for value in call.arguments.iter().filter_map(Argument::as_expression) {
        collect_value(scope, value, prefix, out);
        if !merge {
            break;
        }
    }
    true
}

fn collect_value(
    scope: Option<&Scoping>,
    value: &Expression<'_>,
    path: &str,
    out: &mut RouterShape,
) {
    match value.get_inner_expression() {
        Expression::Identifier(id) => out
            .references
            .push((path.into(), super::reference_key(scope, id))),
        Expression::ObjectExpression(object) => collect_procedures(scope, object, path, out),
        Expression::CallExpression(call) if !path.is_empty() && is_procedure_definition(call) => {
            out.procedures.push(path.into());
        }
        Expression::CallExpression(call) => {
            collect_router(scope, call, path, out);
        }
        _ => {}
    }
}

fn is_router_callee(callee: &Expression<'_>) -> bool {
    match callee {
        Expression::Identifier(id) => matches!(
            id.name.as_str(),
            "router" | "createTRPCRouter" | "createTrpcRouter"
        ),
        Expression::StaticMemberExpression(member) => member.property.name.as_str() == "router",
        _ => false,
    }
}

fn collect_procedures(
    scope: Option<&Scoping>,
    object: &ObjectExpression<'_>,
    prefix: &str,
    out: &mut RouterShape,
) {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key) else {
            continue;
        };
        let path = if prefix.is_empty() {
            key.to_string()
        } else {
            format!("{prefix}.{key}")
        };
        collect_value(scope, &property.value, &path, out);
    }
}

fn is_procedure_definition(call: &CallExpression<'_>) -> bool {
    match &call.callee {
        Expression::StaticMemberExpression(member) => {
            matches!(
                member.property.name.as_str(),
                "query" | "mutation" | "subscription"
            )
        }
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
