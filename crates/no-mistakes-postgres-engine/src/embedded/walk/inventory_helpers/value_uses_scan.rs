//! Lexical scope scan for `value_uses`.

use super::value_uses::BindingKind;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Class, Expression,
    ForInStatement, ForOfStatement, ForStatement, Function, ImportDeclaration,
    ImportDeclarationSpecifier, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;

const ASSERT_MODULES: [&str; 5] = [
    "assert",
    "assert/strict",
    "node:assert",
    "node:assert/strict",
    "http-assert",
];
const COLLECTIONS: [&str; 4] = ["Map", "Set", "WeakMap", "WeakSet"];
const KEYED: [&str; 4] = ["get", "has", "set", "delete"];

pub(super) struct Scan<'r> {
    pub(super) reassigned: &'r FxHashSet<String>,
    pub(super) scopes: Vec<FxHashMap<String, BindingKind>>,
    out: FxHashSet<(u32, u32)>,
    collections: FxHashSet<String>,
}

impl<'r> Scan<'r> {
    pub(super) fn new(reassigned: &'r FxHashSet<String>) -> Self {
        Self {
            reassigned,
            scopes: vec![FxHashMap::default()],
            out: FxHashSet::default(),
            collections: FxHashSet::default(),
        }
    }

    pub(super) fn finish(self) -> (FxHashSet<(u32, u32)>, FxHashSet<String>) {
        (self.out, self.collections)
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        let module = no_mistakes_ts_facts::ast::js_literal(&decl.source);
        let is_assert = ASSERT_MODULES.contains(&module.as_ref());
        for specifier in decl.specifiers.iter().flatten() {
            let asserts = is_assert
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
            self.bind(specifier.local().name.to_string(), kind);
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
        walk::walk_function(self, func, flags);
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.push_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop();
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.scopes.push(FxHashMap::default());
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
                    let name = id.name.to_string();
                    if self.scopes.len() == 1 {
                        self.collections.insert(name.clone());
                    }
                    self.bind(name, BindingKind::Collection);
                    continue;
                }
            }
            self.shadow_pattern(&declarator.id);
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id)
                if self.lookup(id.name.as_str()) == Some(BindingKind::Assert) =>
            {
                for arg in &call.arguments {
                    if let Some(expr) = arg.as_expression() {
                        self.out.insert((expr.span().start, expr.span().end));
                    }
                }
            }
            Expression::StaticMemberExpression(member) => {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) {
                    let prop = member.property.name.as_str();
                    match self.lookup(id.name.as_str()) {
                        Some(BindingKind::Assert) if prop == "ok" => {
                            for arg in &call.arguments {
                                if let Some(expr) = arg.as_expression() {
                                    self.out.insert((expr.span().start, expr.span().end));
                                }
                            }
                        }
                        Some(BindingKind::Collection) if KEYED.contains(&prop) => {
                            if let Some(expr) =
                                call.arguments.first().and_then(|a| a.as_expression())
                            {
                                self.out.insert((expr.span().start, expr.span().end));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        walk::walk_call_expression(self, call);
    }
}
