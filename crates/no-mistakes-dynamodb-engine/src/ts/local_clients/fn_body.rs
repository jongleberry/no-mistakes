use super::ir::{lower_expr_in_class, ClassCtx, ClientIr};
use super::types::TypeIndex;
use super::unwrap_keep_non_null;
use crate::ts::imports::TsDynamoImports;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, CallExpression, Class, ComputedMemberExpression,
    Expression, ForInStatement, ForOfStatement, Function, FunctionBody, ObjectMethodProperty,
    ReturnStatement, StaticMemberExpression, TSType, ThisExpression, UnaryExpression,
    UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) fn collect_fn_return_exprs(
    body: &FunctionBody<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> Vec<ClientIr> {
    let mut finder = ReturnExprCollector {
        class_ctx,
        imports,
        bindings,
        types,
        out: Vec::new(),
    };
    finder.visit_function_body(body);
    finder.out
}

pub(super) fn fn_writes_or_escapes_this(body: Option<&FunctionBody<'_>>) -> bool {
    let Some(body) = body else {
        return true;
    };
    let mut finder = ThisSafetyCollector {
        this_spans: Vec::new(),
        safe_this_spans: FxHashSet::default(),
        call_callee_objs: FxHashSet::default(),
        in_write_target: false,
    };
    finder.visit_function_body(body);
    finder
        .this_spans
        .iter()
        .any(|span| !finder.safe_this_spans.contains(span))
}

struct ReturnExprCollector<'a> {
    imports: &'a TsDynamoImports,
    bindings: &'a FxHashMap<u32, u32>,
    types: &'a TypeIndex<'a>,
    class_ctx: ClassCtx,
    out: Vec<ClientIr>,
}

impl<'a> Visit<'a> for ReturnExprCollector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_object_method_property(&mut self, _: &ObjectMethodProperty<'a>) {}

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(arg) = &ret.argument {
            let ir =
                lower_expr_in_class(arg, self.imports, self.bindings, self.types, self.class_ctx);
            self.out.push(ir);
        }
    }
}

struct ThisSafetyCollector {
    this_spans: Vec<u32>,
    safe_this_spans: FxHashSet<u32>,
    call_callee_objs: FxHashSet<u32>,
    in_write_target: bool,
}

impl ThisSafetyCollector {
    fn walk_write(&mut self, flag: bool, f: impl FnOnce(&mut Self)) {
        let prev = self.in_write_target;
        self.in_write_target = flag;
        f(self);
        self.in_write_target = prev;
    }

    fn mark_safe_obj(&mut self, object: &Expression<'_>) {
        if !self.in_write_target {
            if let Expression::ThisExpression(t) = unwrap_keep_non_null(object) {
                if !self.call_callee_objs.contains(&t.span.start) {
                    self.safe_this_spans.insert(t.span.start);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for ThisSafetyCollector {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_class(&mut self, _: &Class<'a>) {}

    fn visit_this_expression(&mut self, t: &ThisExpression) {
        self.this_spans.push(t.span.start);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = unwrap_keep_non_null(&call.callee);
        let obj = match callee {
            Expression::StaticMemberExpression(m) => Some(&m.object),
            Expression::ComputedMemberExpression(m) => Some(&m.object),
            _ => None,
        };
        if let Some(obj) = obj {
            if let Expression::ThisExpression(t) = unwrap_keep_non_null(obj) {
                self.call_callee_objs.insert(t.span.start);
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        self.mark_safe_obj(&m.object);
        walk::walk_static_member_expression(self, m);
    }

    fn visit_computed_member_expression(&mut self, m: &ComputedMemberExpression<'a>) {
        self.mark_safe_obj(&m.object);
        walk::walk_computed_member_expression(self, m);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.walk_write(true, |this| {
            walk::walk_assignment_target(this, &assign.left);
        });
        self.visit_expression(&assign.right);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        self.walk_write(true, |this| walk::walk_update_expression(this, expr));
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            self.walk_write(true, |this| walk::walk_unary_expression(this, expr));
            return;
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.visit_expression(&stmt.right);
        self.walk_write(stmt.left.as_assignment_target().is_some(), |this| {
            walk::walk_for_statement_left(this, &stmt.left);
        });
        self.visit_statement(&stmt.body);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.visit_expression(&stmt.right);
        self.walk_write(stmt.left.as_assignment_target().is_some(), |this| {
            walk::walk_for_statement_left(this, &stmt.left);
        });
        self.visit_statement(&stmt.body);
    }
}
