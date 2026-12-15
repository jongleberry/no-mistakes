use super::literals::{unwrap_ast, ObjectEntry, StaticExpr};
use super::visit::TsCollector;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::Expression;

pub(super) fn computed_prop_name(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ast(expr) {
        Expression::StringLiteral(s) => Some(js_literal(s).into_owned()),
        _ => None,
    }
}

impl<'a> TsCollector<'a> {
    pub(super) fn invalidate_member_target<'b>(
        &mut self,
        mut cur: &'b Expression<'b>,
        outer_prop: Option<String>,
        is_delete: bool,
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
                        let replacement = if is_delete && depth == 1 {
                            StaticExpr::Undefined
                        } else {
                            StaticExpr::Dynamic
                        };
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
                    true,
                );
            }
            Expression::ComputedMemberExpression(m) => {
                self.invalidate_member_target(&m.object, computed_prop_name(&m.expression), true);
            }
            _ => {}
        }
    }

    pub(super) fn record_iife_return_exit(&mut self) {
        if let Some((base_depth, _)) = self.iife_return_exits {
            let snap = self.snapshot_for_iife_return(base_depth);
            if let Some((_, exits)) = &mut self.iife_return_exits {
                exits.push(snap);
            }
        }
    }

    pub(super) fn with_fn_scope_inner(&mut self, propagate: bool, walk_fn: impl FnOnce(&mut Self)) {
        let saved = (!propagate).then(|| {
            (
                self.consts.clone(),
                std::mem::take(&mut self.const_shadow_scopes),
                self.command_var_scopes.clone(),
                self.client_var_scopes.clone(),
            )
        });
        let prev_exits = self.iife_return_exits.take();
        if propagate {
            self.iife_return_exits = Some((self.const_shadow_scopes.len(), Vec::new()));
            self.push_const_scope();
        }
        self.push_command_scope();
        self.push_client_scope();
        let prev_immediate = self.immediate_callee_start.take();
        walk_fn(self);
        self.immediate_callee_start = prev_immediate;
        let exits = self.iife_return_exits.take();
        self.iife_return_exits = prev_exits;
        if let Some((consts, shadows, cmds, clients)) = saved {
            self.client_var_scopes = clients;
            self.command_var_scopes = cmds;
            self.const_shadow_scopes = shadows;
            self.consts = consts;
        } else {
            self.pop_client_scope();
            self.pop_command_scope();
            self.pop_const_scope();
            for snap in exits.map(|(_, v)| v).unwrap_or_default() {
                self.join_snapshot(snap);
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
