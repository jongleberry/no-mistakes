use super::ir::{expr_key_repr, lower_expr_in_class, ClassCtx, ClientIr};
use super::types::TypeIndex;
use super::{
    is_absence_literal, is_global_id, is_global_undefined, is_sdk_client_class,
    unwrap_keep_non_null,
};
use crate::ts::imports::TsDynamoImports;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BinaryExpression, BinaryOperator, BindingPattern,
    Expression, FunctionBody, LogicalOperator, Statement, UnaryOperator,
};
use oxc_syntax::operator::AssignmentOperator;
use rustc_hash::FxHashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum FlowKey {
    Var(u32),
    MapKey(u32, String),
    ObjKey(u32, String),
    ClassField {
        class_span: u32,
        is_static: bool,
        name: String,
    },
    ClassRefField {
        class_bid: u32,
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FlowAssignOp {
    Assign,
    Coalesce,
    Other,
}

#[derive(Clone, Debug)]
pub(super) enum FlowStmt {
    VarDecl {
        bid: u32,
        init: ClientIr,
    },
    Assign {
        key: FlowKey,
        op: FlowAssignOp,
        rhs: ClientIr,
    },
    MapSet {
        map: u32,
        key_repr: Option<String>,
        value: ClientIr,
    },
    MapInvalidate(u32),
    Return(Option<ClientIr>),
    Throw,
    If {
        defined_when_true: Vec<FlowKey>,
        defined_when_false: Vec<FlowKey>,
        then_body: Vec<Self>,
        else_body: Vec<Self>,
    },
    Block(Vec<Self>),
    Other,
}

pub(super) fn lower_flow_body(
    body: &FunctionBody<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> Vec<FlowStmt> {
    let mut out = Vec::new();
    for stmt in &body.statements {
        lower_stmt(stmt, imports, bindings, types, class_ctx, &mut out);
    }
    out
}

fn lower_stmt(
    stmt: &Statement<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
    out: &mut Vec<FlowStmt>,
) {
    match stmt {
        Statement::VariableDeclaration(var) => {
            for d in &var.declarations {
                if let BindingPattern::BindingIdentifier(id) = &d.id {
                    let bid = bindings
                        .get(&id.span.start)
                        .copied()
                        .unwrap_or(id.span.start);
                    let init = d.init.as_ref().map_or(ClientIr::Absence, |e| {
                        lower_expr_in_class(e, imports, bindings, types, class_ctx)
                    });
                    out.push(FlowStmt::VarDecl { bid, init });
                } else {
                    out.push(FlowStmt::Other);
                }
            }
        }
        Statement::ExpressionStatement(es) => {
            lower_expr_stmt(&es.expression, imports, bindings, types, class_ctx, out);
        }
        Statement::ReturnStatement(ret) => {
            let arg = ret
                .argument
                .as_ref()
                .map(|e| lower_expr_in_class(e, imports, bindings, types, class_ctx));
            out.push(FlowStmt::Return(arg));
        }
        Statement::ThrowStatement(_) => out.push(FlowStmt::Throw),
        Statement::BlockStatement(b) => {
            let mut inner = Vec::new();
            for s in &b.body {
                lower_stmt(s, imports, bindings, types, class_ctx, &mut inner);
            }
            out.push(FlowStmt::Block(inner));
        }
        Statement::IfStatement(ifs) => {
            let (defined_when_true, defined_when_false) =
                extract_flow_guard(&ifs.test, imports, bindings, class_ctx);
            let mut then_body = Vec::new();
            lower_stmt(
                &ifs.consequent,
                imports,
                bindings,
                types,
                class_ctx,
                &mut then_body,
            );
            let mut else_body = Vec::new();
            if let Some(alt) = &ifs.alternate {
                lower_stmt(alt, imports, bindings, types, class_ctx, &mut else_body);
            }
            out.push(FlowStmt::If {
                defined_when_true,
                defined_when_false,
                then_body,
                else_body,
            });
        }
        Statement::EmptyStatement(_)
        | Statement::FunctionDeclaration(_)
        | Statement::TSTypeAliasDeclaration(_)
        | Statement::TSInterfaceDeclaration(_) => {}
        _ => out.push(FlowStmt::Other),
    }
}

include!("flow_ir_expr.rs");
include!("flow_ir_guards.rs");
