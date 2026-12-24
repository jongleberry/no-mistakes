//! Where a file refers to its bindings and where each one is declared, so that
//! a handler can be followed to the bindings it ends up using.

use crate::fx::{FxHashMap, FxHashSet};
use crate::ts_queues::usage::root_binding::root_binding;
use oxc_ast::ast::{
    Argument, CallExpression, Class, Expression, Function, IdentifierReference, NewExpression,
    Program, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

pub(super) struct HandlerIndex {
    /// Value references, sorted by where they start.
    references: Vec<(u32, SymbolId)>,
    declarations: FxHashMap<SymbolId, Vec<Span>>,
    /// The arguments of the methods called on a binding.
    given: FxHashMap<SymbolId, Vec<Span>>,
    variables: FxHashSet<SymbolId>,
    /// Bindings that can hold something their declaration does not show:
    /// written to, passed to a call, or declared without a value.
    changeable: FxHashSet<SymbolId>,
}

impl HandlerIndex {
    pub(super) fn build(program: &Program<'_>, scoping: &Scoping) -> Self {
        let mut collector = Collector {
            scoping,
            index: Self {
                references: Vec::new(),
                declarations: FxHashMap::default(),
                given: FxHashMap::default(),
                variables: FxHashSet::default(),
                changeable: FxHashSet::default(),
            },
        };
        collector.visit_program(program);
        collector.index.references.sort_by_key(|(start, _)| *start);
        collector.index
    }

    /// The `targets` that the code in `handler` uses, itself or through the
    /// functions and variables it refers to. `None` when one of those
    /// variables can change, so that the declarations do not tell.
    pub(super) fn reached(
        &self,
        handler: Span,
        targets: &FxHashSet<SymbolId>,
        scoping: &Scoping,
    ) -> Option<FxHashSet<SymbolId>> {
        let mut pending = vec![handler];
        let mut followed = FxHashSet::default();
        let mut reached = FxHashSet::default();
        while let Some(span) = pending.pop() {
            let from = self.references.partition_point(|(at, _)| *at < span.start);
            let inside = self.references[from..].iter();
            for &(_, symbol) in inside.take_while(|(at, _)| *at < span.end) {
                if targets.contains(&symbol) {
                    reached.insert(symbol);
                    continue;
                }
                // A binding declared here is already being read.
                let declared = scoping.symbol_span(symbol).start;
                if (span.start..span.end).contains(&declared) || !followed.insert(symbol) {
                    continue;
                }
                if self.variables.contains(&symbol) && self.changeable.contains(&symbol) {
                    return None;
                }
                // An import or a parameter has no declaration here to add to.
                if let Some(declared) = self.declarations.get(&symbol) {
                    let given = self.given.get(&symbol).into_iter().flatten();
                    pending.extend(declared.iter().chain(given));
                }
            }
        }
        Some(reached)
    }
}

struct Collector<'s> {
    scoping: &'s Scoping,
    index: HandlerIndex,
}

impl Collector<'_> {
    fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.scoping.get_reference(reference).symbol_id()
    }

    fn declare(&mut self, symbol: Option<SymbolId>, span: Span) {
        if let Some(symbol) = symbol {
            let spans = self.index.declarations.entry(symbol).or_default();
            spans.push(span);
        }
    }

    /// What a method is given can stay in the binding it is called on.
    fn give(&mut self, call: &CallExpression) {
        let ends = call.arguments.first().zip(call.arguments.last());
        let root = root_binding(&call.callee).and_then(|root| self.symbol(root));
        if let (Some((first, last)), Some(symbol)) = (ends, root) {
            let span = Span::new(first.span().start, last.span().end);
            self.index.given.entry(symbol).or_default().push(span);
        }
    }

    /// A call can put something into an object it is given.
    fn pass(&mut self, arguments: &[Argument]) {
        for argument in arguments {
            let expression = match argument {
                Argument::SpreadElement(spread) => Some(&spread.argument),
                argument => argument.as_expression(),
            };
            let expression = expression.map(Expression::get_inner_expression);
            if let Some(Expression::Identifier(identifier)) = expression {
                let symbol = self.symbol(identifier);
                self.index.changeable.extend(symbol);
            }
        }
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let Some(reference) = identifier.reference_id.get() else {
            return;
        };
        let reference = self.scoping.get_reference(reference);
        let flags = reference.flags();
        let Some(symbol) = reference.symbol_id().filter(|_| flags.is_value()) else {
            return;
        };
        let at = identifier.span.start;
        self.index.references.push((at, symbol));
        if flags.is_write() || flags.is_member_write_target() {
            self.index.changeable.insert(symbol);
        }
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let symbol = function.id.as_ref().and_then(|id| id.symbol_id.get());
        self.declare(symbol, function.span);
        walk::walk_function(self, function, flags);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        let symbol = class.id.as_ref().and_then(|id| id.symbol_id.get());
        self.declare(symbol, class.span);
        walk::walk_class(self, class);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        for id in declarator.id.get_binding_identifiers() {
            let Some(symbol) = id.symbol_id.get() else {
                continue;
            };
            self.index.variables.insert(symbol);
            match &declarator.init {
                Some(init) => self.declare(Some(symbol), init.span()),
                None => {
                    self.index.changeable.insert(symbol);
                }
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.pass(&call.arguments);
        self.give(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, new_expression: &NewExpression<'a>) {
        // A worker only runs what it is given.
        let callee = &new_expression.callee;
        if !matches!(callee, Expression::Identifier(id) if id.name == "Worker") {
            self.pass(&new_expression.arguments);
        }
        walk::walk_new_expression(self, new_expression);
    }
}
