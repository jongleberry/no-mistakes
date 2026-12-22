//! Seeds `domain_tainted` with operands that select rows in `.find`/`.filter`
//! predicates on closed-domain arrays, before parameter defaults and statements
//! are walked.
use super::super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::embedded::walk::resolve::for_each_bound_name;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, CallExpression, Expression, FormalParameters,
    Function, FunctionBody, IdentifierReference, Statement, TSType, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn prepare_function_taint(
        &mut self,
        params: &FormalParameters<'_>,
        body: Option<&FunctionBody<'_>>,
    ) {
        if let Some(body) = body {
            self.seed_selecting_operands_in_statements(&body.statements);
        }
        self.note_parameter_domain_taint(params);
    }

    pub(in crate::embedded::walk) fn prepare_arrow_taint(
        &mut self,
        params: &FormalParameters<'_>,
        body: &ArrowFunctionBody<'_>,
    ) {
        let mut collector = SelectOperandCollector {
            visitor: self,
            names: Vec::new(),
        };
        collector.visit_arrow_function_body(body);
        self.mark_seeded_operands(collector.names);
        self.note_parameter_domain_taint(params);
    }

    pub(in crate::embedded::walk) fn seed_selecting_operands_in_statements(
        &mut self,
        statements: &[Statement<'_>],
    ) {
        let mut collector = SelectOperandCollector {
            visitor: self,
            names: Vec::new(),
        };
        for statement in statements {
            collector.visit_statement(statement);
        }
        self.mark_seeded_operands(collector.names);
    }

    fn mark_seeded_operands(&mut self, names: Vec<String>) {
        for name in names {
            if self.domain_scope(&name).is_some() {
                self.mark_domain_tainted(&name);
            }
        }
    }

    fn is_domain_array_expr(&self, mut expr: &Expression<'_>) -> bool {
        loop {
            match unwrap_ts_wrappers(expr) {
                Expression::Identifier(id) => {
                    let name = id.name.as_str();
                    let domains = self.domains();
                    let in_module_consts = self
                        .literal_objects
                        .closed
                        .const_literal_arrays
                        .first()
                        .is_some_and(|frame| frame.contains_key(name));
                    return self.array_rows(name).is_some()
                        || (matches!(self.domain_scope(name), None | Some(0))
                            && (in_module_consts
                                || domains.import_names.contains(name)
                                || domains.filtered.contains_key(name)
                                || domains.deferred.filtered.contains_key(name)
                                || domains.values.contains_key(name)));
                }
                Expression::CallExpression(call) => {
                    let Expression::StaticMemberExpression(member) =
                        unwrap_ts_wrappers(&call.callee)
                    else {
                        return false;
                    };
                    if member.property.name != "filter" {
                        return false;
                    }
                    expr = &member.object;
                }
                _ => return false,
            }
        }
    }
}

struct SelectOperandCollector<'a, 'b> {
    visitor: &'a ScopeVisitor<'b>,
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for SelectOperandCollector<'_, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'ast>) {}
    fn visit_function(&mut self, _: &Function<'ast>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'ast>) {}

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
            if matches!(member.property.name.as_str(), "find" | "filter")
                && self.visitor.is_domain_array_expr(&member.object)
            {
                if let Some(arg) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                    collect_callback_operands(unwrap_ts_wrappers(arg), &mut self.names);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}

fn collect_callback_operands(callback: &Expression<'_>, out: &mut Vec<String>) {
    let params = match callback {
        Expression::ArrowFunctionExpression(arrow) => &arrow.params,
        Expression::FunctionExpression(func) => &func.params,
        _ => return,
    };
    let mut local = FxHashSet::default();
    for item in &params.items {
        for_each_bound_name(&item.pattern, &mut |name| {
            local.insert(name.to_owned());
        });
    }
    if let Some(rest) = &params.rest {
        for_each_bound_name(&rest.rest.argument, &mut |name| {
            local.insert(name.to_owned());
        });
    }
    let mut refs = CallbackRefCollector { local, out };
    match callback {
        Expression::ArrowFunctionExpression(arrow) => refs.visit_arrow_function_body(&arrow.body),
        Expression::FunctionExpression(func) => {
            if let Some(body) = &func.body {
                refs.visit_function_body(body);
            }
        }
        _ => {}
    }
}

struct CallbackRefCollector<'a> {
    local: FxHashSet<String>,
    out: &'a mut Vec<String>,
}

impl<'ast> Visit<'ast> for CallbackRefCollector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'ast>) {}

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'ast>) {
        for_each_bound_name(&decl.id, &mut |name| {
            self.local.insert(name.to_owned());
        });
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        let name = id.name.as_str();
        if !self.local.contains(name) {
            self.out.push(name.to_owned());
        }
    }
}
