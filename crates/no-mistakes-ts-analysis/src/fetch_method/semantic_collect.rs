use super::request_type::{
    expr_is_visibly_request, is_global_callee_in, is_request_ts_type_with, is_unbound_in,
    propagate_request_edges, push_request_expr_symbols,
};
use crate::fx::{fx_set, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentTarget, CallExpression, Expression, FormalParameter,
    NewExpression, ObjectExpression, ObjectPropertyKind, Program, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::symbol::SymbolId;

pub(super) struct CollectedFacts {
    pub(super) safe_refs: FxHashSet<ReferenceId>,
    pub(super) possible_request_symbols: FxHashSet<SymbolId>,
}

impl CollectedFacts {
    pub(super) fn collect(program: &Program<'_>, scoping: &Scoping) -> Self {
        let mut collector = SemanticCollector {
            scoping,
            safe_refs: fx_set(),
            possible_request_symbols: fx_set(),
            deferred_request_edges: Vec::new(),
        };
        collector.visit_program(program);
        propagate_request_edges(
            &collector.deferred_request_edges,
            &mut collector.possible_request_symbols,
        );
        Self {
            safe_refs: collector.safe_refs,
            possible_request_symbols: collector.possible_request_symbols,
        }
    }
}

struct SemanticCollector<'s> {
    scoping: &'s Scoping,
    safe_refs: FxHashSet<ReferenceId>,
    possible_request_symbols: FxHashSet<SymbolId>,
    deferred_request_edges: Vec<(SymbolId, SymbolId)>,
}

impl<'a> SemanticCollector<'_> {
    fn mark_safe_arg(&mut self, arg: Option<&Argument<'a>>) {
        if let Some(expr) = arg.and_then(Argument::as_expression) {
            self.mark_safe_expr(expr);
        }
    }

    fn mark_safe_expr(&mut self, expr: &Expression<'a>) {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => {
                if let Some(ref_id) = id.reference_id.get() {
                    self.safe_refs.insert(ref_id);
                }
            }
            Expression::ConditionalExpression(c) => {
                self.mark_safe_expr(&c.consequent);
                self.mark_safe_expr(&c.alternate);
            }
            Expression::LogicalExpression(l) => {
                self.mark_safe_expr(&l.left);
                self.mark_safe_expr(&l.right);
            }
            _ => {}
        }
    }

    fn record_request_source(&mut self, sym_id: SymbolId, expr: &Expression<'_>) {
        if expr_is_visibly_request(expr, self.scoping) {
            self.possible_request_symbols.insert(sym_id);
        } else {
            push_request_expr_symbols(expr, self.scoping, sym_id, &mut self.deferred_request_edges);
        }
    }
}

fn opt_ident_symbol(pattern: &oxc_ast::ast::BindingPattern<'_>) -> Option<SymbolId> {
    pattern
        .get_binding_identifier()
        .and_then(|b| b.symbol_id.get())
}

fn is_request_annotation(
    scoping: &Scoping,
    annotation: &Option<oxc_allocator::Box<'_, oxc_ast::ast::TSTypeAnnotation<'_>>>,
) -> bool {
    annotation.as_ref().is_some_and(|ann| {
        is_request_ts_type_with(&ann.type_annotation, &mut |id| is_unbound_in(scoping, id))
    })
}

impl<'a> Visit<'a> for SemanticCollector<'_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(sym_id) = opt_ident_symbol(&decl.id) {
            if is_request_annotation(self.scoping, &decl.type_annotation) {
                self.possible_request_symbols.insert(sym_id);
            }
            if let Some(init) = &decl.init {
                self.record_request_source(sym_id, init);
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_formal_parameter(&mut self, param: &FormalParameter<'a>) {
        if let Some(sym_id) = opt_ident_symbol(&param.pattern) {
            let init_request = param
                .initializer
                .as_deref()
                .is_some_and(|init| expr_is_visibly_request(init, self.scoping));
            if is_request_annotation(self.scoping, &param.type_annotation) || init_request {
                self.possible_request_symbols.insert(sym_id);
            }
        }
        walk::walk_formal_parameter(self, param);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if let Some(sym_id) = id
                .reference_id
                .get()
                .and_then(|r| self.scoping.get_reference(r).symbol_id())
            {
                self.record_request_source(sym_id, &assign.right);
            }
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_object_expression(&mut self, obj: &ObjectExpression<'a>) {
        for prop in &obj.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = prop {
                self.mark_safe_expr(&spread.argument);
            }
        }
        walk::walk_object_expression(self, obj);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if is_global_callee_in(self.scoping, &call.callee, "fetch") {
            self.mark_safe_arg(call.arguments.first());
            self.mark_safe_arg(call.arguments.get(1));
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        if is_global_callee_in(self.scoping, &new_expr.callee, "Request") {
            self.mark_safe_arg(new_expr.arguments.first());
            self.mark_safe_arg(new_expr.arguments.get(1));
        }
        walk::walk_new_expression(self, new_expr);
    }
}
