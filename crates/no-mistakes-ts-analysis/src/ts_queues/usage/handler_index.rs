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
    references: Vec<Reference>,
    declarations: FxHashMap<SymbolId, Vec<Span>>,
    additions: FxHashMap<SymbolId, Vec<Addition>>,
    /// The handler of each worker, with the code it runs.
    handlers: Vec<(Span, Vec<Span>)>,
}

struct Reference {
    at: u32,
    symbol: SymbolId,
    /// The only member that is read: `email` in `registry.email[name]`, when
    /// `registry` is a `const` object literal, whose members are all in sight.
    /// Empty when the whole binding may be read.
    member: Vec<String>,
}

/// Code that can put something into a binding after its declaration: what it is
/// assigned, what its methods are given, and the calls it is passed to.
struct Addition {
    span: Span,
    /// The binding whose method the call is, when `span` is a callee.
    method_of: Option<SymbolId>,
    /// The member that the call gets instead of the whole binding.
    member: Vec<String>,
    /// Whether the call gets a member at all, also one whose path is not read.
    of_member: bool,
}

impl Addition {
    fn of(span: Span) -> Self {
        Self {
            span,
            method_of: None,
            member: Vec::new(),
            of_member: false,
        }
    }

    /// Whether one path holds the other: `jobs` holds `jobs.sms`, and
    /// `jobs.email` does not.
    fn is_read_by(&self, reference: &Reference) -> bool {
        let mut names = self.member.iter().zip(&reference.member);
        names.all(|(added, read)| added == read)
    }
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
        let mut index = collector.finish();
        for at in 0..index.handlers.len() {
            let handler = index.handlers[at].0;
            index.handlers[at].1 = index.declared_code(handler, scoping);
        }
        index
    }

    /// The `targets` that the code in `handler` uses, itself or through the
    /// functions and variables it refers to. What a call was given as a member
    /// only adds to them: when nothing is found without it, the handler does
    /// not show what it uses, and the result is empty.
    pub(super) fn reached(
        &self,
        handler: Span,
        targets: &FxHashSet<SymbolId>,
        scoping: &Scoping,
    ) -> FxHashSet<SymbolId> {
        let own = self.declared_code(handler, scoping);
        let counts = |addition: &Addition| {
            // A processor that gets a logger does not put itself into it.
            let by_target = addition
                .method_of
                .is_some_and(|root| targets.contains(&root));
            // Nor does a call that only the handler of another worker makes.
            let mut others = self.handlers.iter().filter(|(other, _)| *other != handler);
            let by_other = others.any(|(_, code)| holds(code, addition.span));
            !by_target && (!by_other || holds(&own, addition.span))
        };
        let without = self.follow(handler, targets, scoping, |addition| {
            !addition.of_member && counts(addition)
        });
        if without.targets.is_empty() {
            return without.targets;
        }
        self.follow(handler, targets, scoping, counts).targets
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
            let from = self.references.partition_point(|r| r.at < span.start);
            let inside = self.references[from..].iter();
            for reference in inside.take_while(|r| r.at < span.end) {
                let symbol = reference.symbol;
                if targets.contains(&symbol) {
                    followed.targets.insert(symbol);
                    continue;
                }
                let declared = scoping.symbol_span(symbol).start;
                let here = (span.start..span.end).contains(&declared);
                if !seen.insert((symbol, reference.member.as_slice(), here)) {
                    continue;
                }
                let additions = self.additions.get(&symbol).into_iter().flatten();
                let additions = additions.filter(|a| a.is_read_by(reference) && counts(a));
                pending.extend(additions.map(|a| a.span));
                // A binding declared here is already being read.
                if !here {
                    pending.extend(self.declarations.get(&symbol).into_iter().flatten());
                }
            }
        }
        followed
    }
}

fn holds(code: &[Span], span: Span) -> bool {
    code.iter()
        .any(|part| (part.start..part.end).contains(&span.start))
}
