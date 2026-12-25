use super::body::{summarize_function, BodySource, BodyWalker, ModuleContext, ScopeBinding};
use super::{HelperCallee, InventoryHelper, InventoryHelpers};

use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression, FormalParameters,
    Function, Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

pub(super) fn summarize_expr_helper<'a>(
    ctx: &ModuleContext<'a>,
    init: &Expression<'a>,
    enclosing: &[FxHashMap<String, ScopeBinding>],
    out: &mut InventoryHelpers,
) -> Option<InventoryHelper> {
    match unwrap_ts_wrappers(init) {
        Expression::ArrowFunctionExpression(arrow) => {
            let body = if let Some(expr) = arrow.body.as_expression() {
                BodySource::Expression(expr)
            } else if let ArrowFunctionBody::FunctionBody(block) = &arrow.body {
                BodySource::Block(&block.statements)
            } else {
                return None;
            };
            Some(summarize_function(ctx, &arrow.params, body, enclosing, out))
        }
        Expression::FunctionExpression(func) if !func.generator => {
            let body = func.body.as_ref()?;
            Some(summarize_function(
                ctx,
                &func.params,
                BodySource::Block(&body.statements),
                enclosing,
                out,
            ))
        }
        Expression::Identifier(target) => Some(InventoryHelper {
            alias: Some(HelperCallee::Name(target.name.to_string())),
            ..InventoryHelper::default()
        }),
        Expression::StaticMemberExpression(member) if !member.optional => {
            let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            ctx.imported_namespaces
                .contains(ns.name.as_str())
                .then(|| InventoryHelper {
                    alias: Some(HelperCallee::Member(
                        ns.name.to_string(),
                        member.property.name.to_string(),
                    )),
                    ..InventoryHelper::default()
                })
        }
        _ => None,
    }
}

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn walk_statements(&mut self, stmts: &[Statement<'a>]) {
        for stmt in stmts {
            if let Statement::FunctionDeclaration(func) = stmt {
                if !func.generator {
                    if let (Some(id), Some(_)) = (func.id.as_ref(), func.body.as_ref()) {
                        self.bind_in_scope(
                            id.name.to_string(),
                            ScopeBinding::LocalFn(id.span.start),
                        );
                    }
                }
            }
        }
        for stmt in stmts {
            if let Statement::FunctionDeclaration(func) = stmt {
                if !func.generator {
                    if let (Some(id), Some(body)) = (func.id.as_ref(), func.body.as_ref()) {
                        let start = id.span.start;
                        let enclosing = self.enclosing_scopes();
                        let nested = summarize_function(
                            self.ctx,
                            &func.params,
                            BodySource::Block(&body.statements),
                            &enclosing,
                            self.out,
                        );
                        self.out.scoped.insert(start, nested);
                    }
                }
            }
            self.visit_statement(stmt);
        }
    }

    pub(super) fn walk_block_scoped(&mut self, stmts: &[Statement<'a>]) {
        self.push_scope();
        self.walk_statements(stmts);
        self.pop_scope();
    }

    pub(super) fn walk_function_scoped(&mut self, func: &Function<'a>) {
        self.push_scope();
        self.nested_fn_depth += 1;
        self.walk_params_and_shadow(&func.params);
        if let Some(body) = &func.body {
            self.walk_statements(&body.statements);
        }
        self.nested_fn_depth -= 1;
        self.pop_scope();
    }

    pub(super) fn walk_arrow_scoped(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.push_scope();
        self.walk_params_and_shadow(&arrow.params);
        if let Some(expr) = arrow.body.as_expression() {
            self.record_returned(expr);
            self.visit_quiet(expr);
        } else if let ArrowFunctionBody::FunctionBody(block) = &arrow.body {
            self.walk_statements(&block.statements);
        }
        self.pop_scope();
    }

    fn walk_params_and_shadow(&mut self, params: &FormalParameters<'a>) {
        for param in &params.items {
            self.visit_formal_parameter(param);
            self.record_shadowed_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.visit_formal_parameter_rest(rest);
            self.record_shadowed_pattern(&rest.rest.argument);
        }
        self.mark_parameters();
    }

    pub(super) fn walk_var_decl(&mut self, decl: &VariableDeclaration<'a>) {
        let is_const = decl.kind == VariableDeclarationKind::Const;
        for declarator in &decl.declarations {
            if let Some(init) = &declarator.init {
                if self.bind_local_alias(&declarator.id, init, is_const) {
                    self.visit_binding_pattern(&declarator.id);
                    continue;
                }
                if is_const && super::body_options::bind_import(self, &declarator.id, init) {
                    continue;
                }
                if is_const {
                    if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                        if matches!(
                            unwrap_ts_wrappers(init),
                            Expression::TaggedTemplateExpression(_)
                        ) {
                            self.visit_expression(init);
                            self.bind_in_scope(id.name.to_string(), ScopeBinding::Statement(None));
                            continue;
                        }
                        let enclosing = self.enclosing_scopes();
                        if let Some(nested) =
                            summarize_expr_helper(self.ctx, init, &enclosing, self.out)
                        {
                            let start = id.span.start;
                            self.out.scoped.insert(start, nested);
                            self.bind_in_scope(id.name.to_string(), ScopeBinding::LocalFn(start));
                            self.visit_expression(init);
                            continue;
                        }
                    }
                }
                self.visit_expression(init);
            }
            self.visit_binding_pattern(&declarator.id);
            self.record_shadowed_pattern(&declarator.id);
        }
    }
}
