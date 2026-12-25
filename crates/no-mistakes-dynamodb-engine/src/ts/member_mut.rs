use super::literals::{capture_static_expr, unwrap_ast, ObjectEntry, StaticExpr};
use super::visit::TsCollector;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{AssignmentExpression, BlockStatement, Expression, FunctionBody};
use oxc_ast_visit::walk;
use oxc_syntax::operator::AssignmentOperator;

pub(super) fn computed_prop_name(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ast(expr) {
        Expression::StringLiteral(s) => Some(js_literal(s).into_owned()),
        _ => None,
    }
}

impl<'a> TsCollector<'a> {
    /// What a member holds after `assign`: an absent value, or anything.
    pub(super) fn assigned_member_value(&self, assign: &AssignmentExpression<'_>) -> StaticExpr {
        if assign.operator != AssignmentOperator::Assign {
            return StaticExpr::Dynamic;
        }
        match capture_static_expr(&assign.right, &self.consts) {
            value @ (StaticExpr::Undefined | StaticExpr::Null) => value,
            _ => StaticExpr::Dynamic,
        }
    }

    pub(super) fn invalidate_member_target<'b>(
        &mut self,
        mut cur: &'b Expression<'b>,
        outer_prop: Option<String>,
        value: StaticExpr,
    ) {
        let mut inner_prop = outer_prop;
        let mut depth = 1usize;
        for _ in 0..8 {
            cur = unwrap_ast(cur);
            match cur {
                Expression::Identifier(id) => {
                    let root = id.name.as_str();
                    if let (
                        Some(key),
                        Some(StaticExpr::Object {
                            entries,
                            has_spread,
                            pk_literal,
                        }),
                    ) = (inner_prop, self.consts.get_mut(root))
                    {
                        let kept = depth == 1 && !self.local_clients.member_set_elsewhere(id, &key);
                        let replacement = if kept { value } else { StaticExpr::Dynamic };
                        entries.push(ObjectEntry::Prop(key, replacement));
                        *has_spread = true;
                        *pk_literal = None;
                    } else {
                        self.consts.remove(root);
                    }
                    return;
                }
                Expression::StaticMemberExpression(m) => {
                    inner_prop = Some(m.property.name.as_str().to_owned());
                    depth += 1;
                    cur = &m.object;
                }
                Expression::ComputedMemberExpression(m) => {
                    inner_prop = computed_prop_name(&m.expression);
                    depth += 1;
                    cur = &m.object;
                }
                _ => return,
            }
        }
    }

    pub(super) fn invalidate_delete_expr(&mut self, expr: &Expression<'_>) {
        match unwrap_ast(expr) {
            Expression::StaticMemberExpression(m) => {
                self.invalidate_member_target(
                    &m.object,
                    Some(m.property.name.as_str().to_owned()),
                    StaticExpr::Undefined,
                );
            }
            Expression::ComputedMemberExpression(m) => {
                let prop = computed_prop_name(&m.expression);
                self.invalidate_member_target(&m.object, prop, StaticExpr::Undefined);
            }
            _ => {}
        }
    }

    pub(super) fn walk_block_stmt(&mut self, stmt: &BlockStatement<'a>) {
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        self.push_paginator_scope();
        walk::walk_block_statement(self, stmt);
        self.pop_paginator_scope();
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
    }

    pub(super) fn walk_fn_body(&mut self, body: &FunctionBody<'a>) {
        self.scope_stack.push(body.span);
        self.push_command_scope();
        self.push_client_scope();
        self.push_paginator_scope();
        let fn_depths = (
            self.const_shadow_scopes.len(),
            self.command_var_scopes.len() - 1,
            self.client_var_scopes.len() - 1,
        );
        self.fn_scope_depths.push(fn_depths);
        walk::walk_function_body(self, body);
        self.fn_scope_depths.pop();
        self.pop_paginator_scope();
        self.pop_client_scope();
        self.pop_command_scope();
        self.scope_stack.pop();
    }

    pub(super) fn with_fn_scope_inner(
        &mut self,
        start: u32,
        propagate: bool,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let prev_reachable = self.reachable;
        let prev_breaks = std::mem::take(&mut self.break_exit_frames);
        let prev_jump_gates = std::mem::take(&mut self.finalizer_jump_gates);
        let prev_label = self.pending_label.take();
        self.reachable = true;
        let saved = (!propagate).then(|| {
            (
                self.consts.clone(),
                std::mem::take(&mut self.const_shadow_scopes),
                self.command_var_scopes.clone(),
                self.client_var_scopes.clone(),
                std::mem::take(&mut self.return_exit_frames),
                std::mem::take(&mut self.throw_exit_frames),
            )
        });
        if propagate {
            self.push_return_exit_frame();
            self.push_const_scope();
        }
        if !propagate {
            self.forget_absent_values_set_after(start);
        }
        self.push_command_scope();
        self.push_client_scope();
        let prev_immediate = self.immediate_callee_start.take();
        walk_fn(self);
        self.immediate_callee_start = prev_immediate;
        self.break_exit_frames = prev_breaks;
        self.finalizer_jump_gates = prev_jump_gates;
        self.pending_label = prev_label;
        if let Some((consts, shadows, cmds, clients, frames, throws)) = saved {
            self.throw_exit_frames = throws;
            self.return_exit_frames = frames;
            self.client_var_scopes = clients;
            self.command_var_scopes = cmds;
            self.const_shadow_scopes = shadows;
            self.consts = consts;
            self.reachable = prev_reachable;
        } else {
            self.pop_client_scope();
            self.pop_command_scope();
            self.pop_const_scope();
            let exits = self.pop_return_exit_frame();
            if self.reachable {
                for snap in exits {
                    self.join_snapshot(snap);
                }
                self.reachable = prev_reachable;
            } else {
                let mut iter = exits.into_iter();
                if let Some(first) = iter.next() {
                    self.swap_snapshot(first);
                    for snap in iter {
                        self.join_snapshot(snap);
                    }
                    self.reachable = prev_reachable;
                } else {
                    self.reachable = false;
                }
            }
        }
    }
}

pub(super) fn sync_iife_start(callee: &Expression<'_>) -> Option<u32> {
    match unwrap_ast(callee) {
        Expression::ArrowFunctionExpression(a) if !a.r#async => Some(a.span.start),
        Expression::FunctionExpression(f) if !f.r#async && !f.generator => Some(f.span.start),
        _ => None,
    }
}
