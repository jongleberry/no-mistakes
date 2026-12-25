//! Where a file refers to its bindings and where each one is declared, so that
//! a handler can be followed to the bindings it ends up using.

use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::Span;

#[path = "handler_collector.rs"]
mod handler_collector;
use handler_collector::Collector;

#[derive(Default)]
pub(super) struct HandlerIndex {
    /// Value references, sorted by where they start.
    references: Vec<(u32, SymbolId)>,
    declarations: FxHashMap<SymbolId, Vec<Span>>,
    additions: FxHashMap<SymbolId, Vec<Addition>>,
    /// The handler of each worker, with the code it runs.
    handlers: Vec<(Span, Vec<Span>)>,
}

/// Code that can put something into a binding after its declaration: what it is
/// assigned, what its methods are given, and the calls it is passed to.
struct Addition {
    span: Span,
    /// The binding whose method the call is, when `span` is a callee.
    method_of: Option<SymbolId>,
}

/// What following some code leads to.
#[derive(Default)]
struct Followed {
    code: Vec<Span>,
    targets: FxHashSet<SymbolId>,
}

impl HandlerIndex {
    pub(super) fn build(program: &Program<'_>, scoping: &Scoping) -> Self {
        let mut collector = Collector::new(scoping);
        collector.visit_program(program);
        let mut index = collector.index;
        index.references.sort_by_key(|(start, _)| *start);
        for at in 0..index.handlers.len() {
            let handler = index.handlers[at].0;
            index.handlers[at].1 = index.declared_code(handler, scoping);
        }
        index
    }

    /// The `targets` that the code in `handler` uses, itself or through the
    /// functions and variables it refers to.
    pub(super) fn reached(
        &self,
        handler: Span,
        targets: &FxHashSet<SymbolId>,
        scoping: &Scoping,
    ) -> FxHashSet<SymbolId> {
        let own = self.declared_code(handler, scoping);
        let followed = self.follow(handler, targets, scoping, |addition| {
            // A processor that gets a logger does not put itself into it.
            let by_target = addition
                .method_of
                .is_some_and(|root| targets.contains(&root));
            // Nor does a call that only the handler of another worker makes.
            let mut others = self.handlers.iter().filter(|(other, _)| *other != handler);
            let by_other = others.any(|(_, code)| holds(code, addition.span));
            !by_target && (!by_other || holds(&own, addition.span))
        });
        followed.targets
    }

    /// The code that `handler` runs, as far as declarations show it.
    fn declared_code(&self, handler: Span, scoping: &Scoping) -> Vec<Span> {
        let none = FxHashSet::default();
        self.follow(handler, &none, scoping, |_| false).code
    }

    fn follow(
        &self,
        start: Span,
        targets: &FxHashSet<SymbolId>,
        scoping: &Scoping,
        counts: impl Fn(&Addition) -> bool,
    ) -> Followed {
        let mut pending = vec![start];
        let mut seen = FxHashSet::default();
        let mut followed = Followed::default();
        while let Some(span) = pending.pop() {
            followed.code.push(span);
            let from = self.references.partition_point(|(at, _)| *at < span.start);
            let inside = self.references[from..].iter();
            for &(_, symbol) in inside.take_while(|(at, _)| *at < span.end) {
                if targets.contains(&symbol) {
                    followed.targets.insert(symbol);
                    continue;
                }
                // A binding declared here is already being read.
                let declared = scoping.symbol_span(symbol).start;
                if (span.start..span.end).contains(&declared) || !seen.insert(symbol) {
                    continue;
                }
                let additions = self.additions.get(&symbol).into_iter().flatten();
                pending.extend(additions.filter(|a| counts(a)).map(|a| a.span));
                pending.extend(self.declarations.get(&symbol).into_iter().flatten());
            }
        }
        followed
    }
}

fn holds(code: &[Span], span: Span) -> bool {
    code.iter()
        .any(|part| (part.start..part.end).contains(&span.start))
}
