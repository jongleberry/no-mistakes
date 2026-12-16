use super::extract_uncalled_closures_dynamic::callee_runs_dynamic_code;
use super::extract_uncalled_closures_scan::BindingUses;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, ObjectPropertyKind, Statement, UnaryOperator,
    VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ClosureInitKind {
    Array,
    Other,
}

pub(super) fn collect_direct_anonymous_closures(
    expr: &Expression<'_>,
    out: &mut Vec<u32>,
) -> ClosureInitKind {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => {
            out.push(arrow.span.start);
            ClosureInitKind::Other
        }
        Expression::FunctionExpression(func) if func.id.is_none() => {
            out.push(func.span.start);
            ClosureInitKind::Other
        }
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                if let Some(inner) = element.as_expression() {
                    collect_direct_anonymous_closures(inner, out);
                }
            }
            ClosureInitKind::Array
        }
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(prop) = property {
                    if !prop.key.is_computed() {
                        collect_direct_anonymous_closures(&prop.value, out);
                    }
                }
            }
            ClosureInitKind::Other
        }
        _ => ClosureInitKind::Other,
    }
}

struct EvalOrWithFinder {
    found: bool,
}

impl<'a> Visit<'a> for EvalOrWithFinder {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if self.found {
            return;
        }
        if matches!(statement, Statement::WithStatement(_)) {
            self.found = true;
            return;
        }
        walk::walk_statement(self, statement);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.found {
            return;
        }
        if callee_runs_dynamic_code(&call.callee) {
            self.found = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, new_expr: &oxc_ast::ast::NewExpression<'a>) {
        if self.found {
            return;
        }
        if callee_runs_dynamic_code(&new_expr.callee) {
            self.found = true;
            return;
        }
        walk::walk_new_expression(self, new_expr);
    }
}

impl super::ImportCollector {
    pub(super) fn note_uncalled_closures_in_block(&mut self, statements: &[Statement<'_>]) {
        if self.function_stack.is_empty() {
            return;
        }
        let mut finder = EvalOrWithFinder { found: false };
        for statement in statements {
            finder.visit_statement(statement);
            if finder.found {
                return;
            }
        }
        let mut uses = None;
        for statement in statements {
            let Statement::VariableDeclaration(decl) = statement else {
                continue;
            };
            if !matches!(
                decl.kind,
                VariableDeclarationKind::Const | VariableDeclarationKind::Let
            ) {
                continue;
            }
            for declarator in &decl.declarations {
                let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                    continue;
                };
                let Some(init) = &declarator.init else {
                    continue;
                };
                let mut offsets = Vec::new();
                let kind = collect_direct_anonymous_closures(init, &mut offsets);
                if offsets.is_empty() {
                    continue;
                }
                let index = uses.get_or_insert_with(|| {
                    let mut index = BindingUses::default();
                    for statement in statements {
                        index.visit_statement(statement);
                    }
                    index
                });
                if index.is_safe(id.name.as_str(), kind == ClosureInitKind::Array) {
                    self.uncalled_closures.extend(offsets);
                }
            }
        }
    }

    pub(super) fn note_discarded_uncalled_closures(&mut self, expression: &Expression<'_>) {
        let target = match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Void => {
                &unary.argument
            }
            other => other,
        };
        collect_direct_anonymous_closures(target, &mut self.uncalled_closures);
    }

    pub(super) fn note_inline_length_uncalled_closures(&mut self, expression: &Expression<'_>) {
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Void => {
                collect_direct_anonymous_closures(&unary.argument, &mut self.uncalled_closures);
            }
            Expression::StaticMemberExpression(member) if member.property.name == "length" => {
                let object = crate::syntax_helpers::unwrap_ts_wrappers(&member.object);
                if matches!(object, Expression::ArrayExpression(_)) {
                    collect_direct_anonymous_closures(object, &mut self.uncalled_closures);
                }
            }
            _ => {}
        }
    }
}
