//! Index invocation sites only in files with fetches. A function value has no
//! render effects until a reachable call invokes it.
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression,
    Class, Expression, Function, JSXOpeningElement, MethodDefinition, NewExpression,
    ObjectExpression, ReturnStatement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{HashMap, HashSet};

mod dispatch;
mod evidence;
mod fields;
mod hierarchy;
mod hooks;
mod instance;
mod lost;
mod reach;
mod resolve;
mod trace;
mod uses;
pub(super) use trace::When;

#[derive(Default)]
pub(super) struct Timing<'a> {
    owner: Option<Span>,
    functions: Vec<Span>,
    parents: HashMap<Span, Option<Span>>,
    bindings: HashMap<(Option<Span>, &'a str), Span>,
    params: HashMap<Span, Vec<Option<&'a str>>>,
    argument_sources: HashMap<Span, (Span, &'a Expression<'a>)>,
    calls: HashMap<Span, Vec<&'a CallExpression<'a>>>,
    constructions: HashMap<Span, Vec<&'a Expression<'a>>>,
    constructors: HashMap<Span, Vec<Span>>,
    fields: HashMap<Span, Span>,
    renders: HashMap<Span, Vec<Span>>,
    tags: HashMap<Span, Vec<&'a JSXOpeningElement<'a>>>,
    later: HashMap<Span, Vec<&'a Expression<'a>>>,
    references: HashMap<&'a str, Vec<Span>>,
    state_values: HashSet<Span>,
    arrays: HashSet<Span>,
    blocks: Vec<Span>,
    locals: Vec<(Span, &'a str, Span)>,
    defaults: HashMap<(Span, usize), &'a Expression<'a>>,
    returns: HashMap<Span, Vec<&'a Expression<'a>>>,
    initializers: HashMap<Span, &'a Expression<'a>>,
    instances: instance::Instances<'a>,
    class: Option<Span>,
    methods: Vec<(Span, String, Span)>,
    members: HashMap<Span, HashMap<String, &'a Expression<'a>>>,
    handled: HashSet<Span>,
    events: HashSet<Span>,
    unknown: HashMap<Span, Vec<&'a Expression<'a>>>,
    executors: HashMap<Span, Vec<&'a Expression<'a>>>,
    ambiguous: HashMap<Span, Vec<Span>>,
}

impl<'a> Visit<'a> for Timing<'a> {
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        let f = self.alloc(f);
        if let Some(id) = &f.id {
            let scope = if f.is_expression() {
                Some(f.span)
            } else {
                self.owner
            };
            self.bindings.insert((scope, id.name.as_str()), f.span);
        }
        let outer = self.enter(f.span, &f.params);
        if !f.generator {
            walk::walk_function(self, f, flags);
        }
        self.owner = outer;
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        self.blocks.push(block.span);
        walk::walk_block_statement(self, block);
        self.blocks.pop();
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.register_class(self.alloc(class));
        self.register_fields(self.alloc(class));
        let outer = self.class.replace(class.span);
        walk::walk_class(self, class);
        self.class = outer;
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        self.register_method(method);
        walk::walk_method_definition(self, method);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        if let Some(value) = self.alloc(arrow).get_expression() {
            self.returned(arrow.span, value);
        }
        let outer = self.enter(arrow.span, &self.alloc(arrow).params);
        walk::walk_arrow_function_expression(self, arrow);
        self.owner = outer;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        let decl = self.alloc(decl);
        if let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init) {
            self.declare(id.name.as_str(), init);
        } else {
            self.state_binding(decl);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        let id = self.alloc(id);
        self.references
            .entry(id.name.as_str())
            .or_default()
            .push(id.span);
    }

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        let outer = self.owner;
        self.enter_field(expr.span());
        if let Expression::ArrayExpression(array) = expr {
            self.arrays.insert(array.span);
        }
        self.usage(self.alloc(expr));
        walk::walk_expression(self, expr);
        self.owner = outer;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        if let (Some(owner), Some(arg)) = (self.owner, &self.alloc(stmt).argument) {
            self.returned(owner, arg);
        }
        walk::walk_return_statement(self, stmt);
    }

    fn visit_jsx_opening_element(&mut self, elem: &JSXOpeningElement<'a>) {
        if let Some(owner) = self.owner {
            let tag = self.alloc(elem);
            self.tags.entry(owner).or_default().push(tag);
        }
        self.deferred_props(self.alloc(elem));
        walk::walk_jsx_opening_element(self, elem);
    }

    fn visit_object_expression(&mut self, obj: &ObjectExpression<'a>) {
        self.object(self.alloc(obj));
        walk::walk_object_expression(self, obj);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        let assignment = self.alloc(assignment);
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            self.bind(id.name.as_str(), &assignment.right);
        } else if let Some(member) = assignment.left.as_member_expression() {
            self.assigned_member(member);
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        let expr = self.alloc(expr);
        if matches!(&expr.callee, Expression::Identifier(id) if id.name == "Promise") {
            if let (Some(owner), Some(executor)) = (
                self.owner,
                expr.arguments.first().and_then(Argument::as_expression),
            ) {
                self.handled(executor);
                self.executors.entry(owner).or_default().push(executor);
            }
        }
        self.record_new(expr);
        walk::walk_new_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(owner) = self.owner {
            let call = self.alloc(call);
            self.ref_member(call);
            self.hook_dependencies(call);
            self.handled(&call.callee);
            for arg in call.arguments.iter().filter_map(Argument::as_expression) {
                if matches!(arg.get_inner_expression(), Expression::Identifier(_))
                    || arg.get_inner_expression().as_member_expression().is_some()
                {
                    self.argument_sources.insert(arg.span(), (owner, arg));
                }
                self.handled(arg);
            }
            self.calls.entry(owner).or_default().push(call);
        }
        walk::walk_call_expression(self, call);
    }
}
