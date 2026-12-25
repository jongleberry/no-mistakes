//! Lexical scope scan for `value_uses`.

use super::value_uses::{BindingKind, ASSERT_MODULES, COLLECTIONS};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Class,
    Expression, ForInStatement, ForOfStatement, ForStatement, Function, ImportDeclaration,
    ImportDeclarationSpecifier, Program, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(super) struct Scan<'r> {
    pub(super) reassigned: &'r FxHashSet<String>,
    pub(super) shadowed_types: &'r FxHashSet<String>,
    pub(super) scopes: Vec<FxHashMap<String, BindingKind>>,
    out: FxHashSet<(u32, u32)>,
    collections: FxHashSet<String>,
}

impl<'r> Scan<'r> {
    pub(super) fn new(
        reassigned: &'r FxHashSet<String>,
        shadowed_types: &'r FxHashSet<String>,
    ) -> Self {
        Self {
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
        self.predeclare_hoisted(&program.body);
        walk::walk_program(self, program);
    }

    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        let module = no_mistakes_ts_facts::ast::js_literal(&decl.source);
        let is_assert = ASSERT_MODULES.contains(&module.as_ref());
        for specifier in decl.specifiers.iter().flatten() {
            let local = specifier.local().name.as_str();
            let asserts = is_assert
                && !self.reassigned.contains(local)
                && match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        matches!(named.imported.name().as_ref(), "ok" | "strict")
                    }
                    _ => true,
                };
            let kind = if asserts {
                BindingKind::Assert
            } else {
                BindingKind::Shadowed
            };
            self.bind(local.to_owned(), kind);
        }
        walk::walk_import_declaration(self, decl);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if let Some(id) = &class.id {
            self.bind(id.name.to_string(), BindingKind::Shadowed);
        }
        self.scopes.push(FxHashMap::default());
        walk::walk_class(self, class);
        self.scopes.pop();
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        if let Some(id) = &func.id {
            self.bind(id.name.to_string(), BindingKind::Shadowed);
        }
        self.push_params(&func.params);
        if let Some(body) = &func.body {
            self.predeclare_hoisted(&body.statements);
        }
        walk::walk_function(self, func, flags);
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.push_params(&arrow.params);
        if let ArrowFunctionBody::FunctionBody(body) = &arrow.body {
            self.predeclare_hoisted(&body.statements);
        }
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop();
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.scopes.push(FxHashMap::default());
        self.predeclare_block_functions(&block.body);
        walk::walk_block_statement(self, block);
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
                    .map(unwrap_ts_wrappers)
                    .is_some_and(|init| {
                        matches!(
                            init,
                            Expression::NewExpression(made)
                                if matches!(
                                    &made.callee,
                                    Expression::Identifier(ctor)
                                        if COLLECTIONS.contains(&ctor.name.as_str())
                                            && self.lookup(ctor.name.as_str()).is_none()
                                )
                        )
                    });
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

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call_value_uses(call);
        walk::walk_call_expression(self, call);
    }
}
