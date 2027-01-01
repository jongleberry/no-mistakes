//! Go `switch` and `select` lowering.
use super::super::model::StmtIr;
use super::exprs::extract_expr_effects;
use super::names::{hide_all, switch_alias};
use super::nil_checks::switch_case_guards;
use super::stmts::{extract_block, extract_stmt, scope};
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn extract_switch(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut scoped = Vec::new();
    let alias = switch_alias(node, ctx);
    let has_scope = alias.is_some() || node.child_by_field_name("initializer").is_some();
    let dest: &mut Vec<StmtIr> = if has_scope { &mut scoped } else { &mut *out };
    if let Some(init) = node.child_by_field_name("initializer") {
        extract_stmt(init, ctx, dest);
    }
    let switched = node.child_by_field_name("value");
    if let Some(val) = switched {
        extract_expr_effects(val, ctx, dest);
    }
    hide_all(alias, node, false, dest);
    let mut cur = node.walk();
    let cases: Vec<_> = node
        .named_children(&mut cur)
        .filter(|n| matches!(n.kind(), "expression_case" | "type_case" | "default_case"))
        .collect();
    let mut arms = Vec::new();
    let mut next_body = Vec::new();
    let guards = switch_case_guards(node, switched, &cases, ctx);
    for (case, guard) in cases.iter().zip(guards).rev() {
        let value = case.child_by_field_name("value");
        let mut arm = Vec::new();
        if let Some(val) = value {
            extract_expr_effects(val, ctx, &mut arm);
        }
        let mut body = Vec::new();
        let mut last = None;
        let mut case_walk = case.walk();
        for child in case.named_children(&mut case_walk) {
            if child.kind() == "statement_list" {
                body.extend(extract_block(child, ctx));
                let mut list_walk = child.walk();
                let stmts = child.named_children(&mut list_walk);
                last = stmts.filter(|n| n.kind() != "comment").last().or(last);
            } else if Some(child) != value {
                extract_stmt(child, ctx, &mut body);
            }
        }
        if last.is_some_and(|stmt| stmt.kind() == "fallthrough_statement") {
            body = vec![scope(body)];
            body.append(&mut next_body);
        }
        arm.extend(body.iter().cloned());
        next_body = body;
        if let Some(guard) = guard {
            arm.insert(0, guard);
        }
        arms.push(arm);
    }
    arms.reverse();
    dest.push(StmtIr::Branch {
        arms,
        exhaustive: cases.iter().any(|case| case.kind() == "default_case"),
    });
    if has_scope {
        out.push(scope(scoped));
    }
}

pub(super) fn extract_select(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut arms = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        match child.kind() {
            "communication_case" | "default_case" => {
                let mut arm = Vec::new();
                let mut case_walk = child.walk();
                for stmt in child.named_children(&mut case_walk) {
                    extract_stmt(stmt, ctx, &mut arm);
                }
                arms.push(arm);
            }
            _ => {}
        }
    }
    out.push(StmtIr::Branch {
        exhaustive: !arms.is_empty(),
        arms,
    });
}
