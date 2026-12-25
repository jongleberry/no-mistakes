//! Module-level constants and clients, known before the walk starts.

use super::const_scope::declared_value;
use super::imports::TsDynamoImports;
use super::literals::{capture_static_expr, ConstBindings, StaticExpr};
use super::local_clients::{self, ClientSlot, LocalClientIndex};
use oxc_ast::ast::{BindingPattern, Declaration, Program, Statement, VariableDeclaration};
use rustc_hash::FxHashMap;

pub(super) fn collect_top_consts(
    program: &Program<'_>,
    consts: &mut ConstBindings,
    imports: &TsDynamoImports,
    local_clients: &LocalClientIndex,
    client_vars: &mut FxHashMap<String, ClientSlot>,
) {
    for stmt in &program.body {
        if let Statement::VariableDeclaration(var) = stmt {
            record_var_decl(var, consts, imports, local_clients, client_vars);
        } else if let Statement::ExportDeclaration(exp) = stmt {
            if let Declaration::VariableDeclaration(var) = &exp.declaration {
                record_var_decl(var, consts, imports, local_clients, client_vars);
            }
        }
    }
}

fn record_var_decl(
    var: &VariableDeclaration<'_>,
    consts: &mut ConstBindings,
    imports: &TsDynamoImports,
    local_clients: &LocalClientIndex,
    client_vars: &mut FxHashMap<String, ClientSlot>,
) {
    for decl in &var.declarations {
        let Some(init) = &decl.init else {
            for id in decl.id.get_binding_identifiers() {
                let name = id.name.as_str().to_owned();
                let bid = local_clients.binding_id(id.span.start);
                let slot = local_clients
                    .resolved_client_slot(bid)
                    .unwrap_or_else(|| ClientSlot::unrelated().with_binding(bid));
                client_vars.insert(name.clone(), slot);
                let value = declared_value(local_clients, bid, StaticExpr::Undefined);
                consts.insert(name, value);
            }
            continue;
        };
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            for id in decl.id.get_binding_identifiers() {
                let name = id.name.as_str().to_owned();
                let bid = local_clients.binding_id(id.span.start);
                let slot = local_clients
                    .resolved_client_slot(bid)
                    .unwrap_or_else(|| ClientSlot::unrelated().with_binding(bid));
                client_vars.insert(name.clone(), slot);
                consts.insert(name, StaticExpr::Dynamic);
            }
            continue;
        };
        let name = id.name.as_str().to_owned();
        let bid = local_clients.binding_id(id.span.start);
        let mut slot = local_clients.eval_init_slot(imports, init, id.span.start);
        if slot.state == local_clients::ClientValue::Unrelated {
            if let Some(typed) = local_clients.resolved_client_slot(bid) {
                slot = typed;
            }
        }
        client_vars.insert(name.clone(), slot);
        let captured = capture_static_expr(init, consts);
        let value = declared_value(local_clients, bid, captured);
        consts.insert(name, value);
    }
}
