//! Lexical scope scan for `value_uses`.

use super::value_uses::BindingKind;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Class,
    ClassType, ForInStatement, ForOfStatement, ForStatement, Function, FunctionType, Program,
    StaticBlock, SwitchStatement, TSModuleBlock, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(super) struct Scan<'r> {
    pub(super) errors: &'r mut FxHashSet<u32>,
    pub(super) reassigned: &'r FxHashSet<String>,
    pub(super) shadowed_types: &'r FxHashSet<String>,
    pub(super) scopes: Vec<FxHashMap<String, BindingKind>>,
    out: FxHashSet<(u32, u32)>,
    collections: FxHashSet<String>,
}

impl<'r> Scan<'r> {
    pub(super) fn new(
        errors: &'r mut FxHashSet<u32>,
        reassigned: &'r FxHashSet<String>,
        shadowed_types: &'r FxHashSet<String>,
    ) -> Self {
        Self {
            errors,
            reassigned,
            shadowed_types,
            scopes: vec![FxHashMap::default()],
            out: FxHashSet::default(),
            collections: FxHashSet::default(),
        }
    }

    pub(super) fn record_value_use(&mut self, span: (u32, u32)) {
        self.out.insert(span);
    }

    pub(super) fn finish(self) -> (FxHashSet<(u32, u32)>, FxHashSet<String>) {
        (self.out, self.collections)
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_program(&mut self, program: &Program<'a>) {
        self.predeclare_imports(&program.body);
        self.predeclare_var_scope(&program.body);
        walk::walk_program(self, program);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        let is_expr = class.r#type == ClassType::ClassExpression;
        if !is_expr {
            if let Some(id) = &class.id {
                self.bind(id.name.to_string(), BindingKind::Shadowed);
            }
        }
        self.scopes.push(FxHashMap::default());
        if is_expr {
            if let Some(id) = &class.id {
                self.bind(id.name.to_string(), BindingKind::Shadowed);
            }
        }
        walk::walk_class(self, class);
        self.scopes.pop();
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.scopes.push(FxHashMap::default());
        self.predeclare_var_scope(&block.body);
        walk::walk_static_block(self, block);
        self.scopes.pop();
    }

    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        self.scopes.push(FxHashMap::default());
        self.predeclare_var_scope(&block.body);
        walk::walk_ts_module_block(self, block);
        self.scopes.pop();
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let is_expr = matches!(
            func.r#type,
            FunctionType::FunctionExpression | FunctionType::TSEmptyBodyFunctionExpression
        );
        if !is_expr {
            if let Some(id) = &func.id {
                self.bind(id.name.to_string(), BindingKind::Shadowed);
            }
        }
        self.scopes.push(FxHashMap::default());
        if is_expr {
            if let Some(id) = &func.id {
                self.bind(id.name.to_string(), BindingKind::Shadowed);
            }
        }
        self.bind_params(&func.params);
        if let Some(body) = &func.body {
            self.predeclare_var_scope(&body.statements);
        }
        walk::walk_function(self, func, flags);
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.scopes.push(FxHashMap::default());
        self.bind_params(&arrow.params);
        if let ArrowFunctionBody::FunctionBody(body) = &arrow.body {
            self.predeclare_var_scope(&body.statements);
        }
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop();
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.scopes.push(FxHashMap::default());
        self.predeclare_lexical(&block.body);
        walk::walk_block_statement(self, block);
        self.scopes.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_expression(&stmt.discriminant);
        self.scopes.push(FxHashMap::default());
        for case in &stmt.cases {
            self.predeclare_lexical(&case.consequent);
        }
        for case in &stmt.cases {
            self.visit_switch_case(case);
        }
        self.scopes.pop();
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.scopes.push(FxHashMap::default());
        walk::walk_for_statement(self, stmt);
        self.scopes.pop();
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.scopes.push(FxHashMap::default());
        walk::walk_for_in_statement(self, stmt);
        self.scopes.pop();
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.scopes.push(FxHashMap::default());
        walk::walk_for_of_statement(self, stmt);
        self.scopes.pop();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.scopes.push(FxHashMap::default());
        if let Some(param) = &clause.param {
            self.shadow_pattern(&param.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.scopes.pop();
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        for declarator in &decl.declarations {
            let is_collection = decl.kind == VariableDeclarationKind::Const
                && declarator
                    .init
                    .as_ref()
                    .is_some_and(|init| self.is_builtin_collection_new(init));
            if is_collection {
                if let Some(id) = declarator.id.get_binding_identifier() {
                    if !self.reassigned.contains(id.name.as_str()) {
                        let name = id.name.to_string();
                        if self.scopes.len() == 1 {
                            self.collections.insert(name.clone());
                        }
                        self.bind(name, BindingKind::Collection);
                        continue;
                    }
                }
            }
            if decl.kind != VariableDeclarationKind::Var {
                self.shadow_pattern(&declarator.id);
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_new_expression(&mut self, expr: &oxc_ast::ast::NewExpression<'a>) {
        self.record_builtin_error(expr);
        walk::walk_new_expression(self, expr);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call_value_uses(call);
        walk::walk_call_expression(self, call);
    }
}
