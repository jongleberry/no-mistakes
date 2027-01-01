//! Index invocation sites only in files with fetches. A function value has no
//! render effects until a reachable call invokes it.
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, CallExpression, Expression, FormalParameters, Function,
    MethodDefinition, Program, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashMap;

mod trace;
pub(super) use trace::When;

#[derive(Default)]
pub(super) struct Timing<'a> {
    owner: Option<Span>,
    functions: Vec<Span>,
    parents: HashMap<Span, Option<Span>>,
    aliases: HashMap<Span, &'a str>,
    bindings: HashMap<(Option<Span>, &'a str), Span>,
    params: HashMap<Span, Vec<Option<&'a str>>>,
    calls: HashMap<Span, Vec<&'a CallExpression<'a>>>,
    renders: Vec<Span>,
}

impl<'a> Timing<'a> {
    pub(super) fn collect(program: &'a Program<'a>) -> Self {
        let mut index = Self::default();
        index.visit_program(program);
        index
    }

    fn enter(&mut self, span: Span, params: &'a FormalParameters<'a>) -> Option<Span> {
        self.functions.push(span);
        self.parents.insert(span, self.owner);
        self.params.insert(
            span,
            params
                .items
                .iter()
                .map(|p| {
                    p.pattern
                        .get_binding_identifier()
                        .map(|id| id.name.as_str())
                })
                .collect(),
        );
        self.owner.replace(span)
    }
}

impl<'a> Visit<'a> for Timing<'a> {
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        let f = self.alloc(f);
        if let Some(id) = &f.id {
            self.bindings.insert((self.owner, id.name.as_str()), f.span);
        }
        let outer = self.enter(f.span, &f.params);
        if !f.generator {
            walk::walk_function(self, f, flags);
        }
        self.owner = outer;
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        if method.key.is_specific_static_name("render") {
            self.renders.push(method.value.span);
        }
        walk::walk_method_definition(self, method);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let outer = self.enter(arrow.span, &self.alloc(arrow).params);
        walk::walk_arrow_function_expression(self, arrow);
        self.owner = outer;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        let decl = self.alloc(decl);
        if let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init) {
            let init = init.get_inner_expression();
            let value = match init {
                Expression::CallExpression(call)
                    if crate::react_traits::analyze::components::react_callee_name(
                        &call.callee,
                    ) == Some("useCallback") =>
                {
                    call.arguments
                        .first()
                        .and_then(Argument::as_expression)
                        .map(Expression::get_inner_expression)
                        .unwrap_or(init)
                }
                _ => init,
            };
            if let Expression::Identifier(alias) = value {
                self.aliases.insert(value.span(), alias.name.as_str());
            }
            self.bindings
                .insert((self.owner, id.name.as_str()), value.span());
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(owner) = self.owner {
            let call = self.alloc(call);
            self.calls.entry(owner).or_default().push(call);
        }
        walk::walk_call_expression(self, call);
    }
}
