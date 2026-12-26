//! Whether a query object still holds the `text` that the walk followed.
//!
//! The walk follows changes in the order of the code. The whole file is seen here,
//! because a function or a loop can change the object at another time.

use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;

mod notes;
mod visit;

type Span = (u32, u32);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::embedded) enum Held {
    /// As the walk read it.
    Whole,
    /// The text can be longer than what was read, or was passed to other code.
    Start,
}

#[derive(Clone, Default)]
struct Place {
    function: u32,
    loops: Vec<u32>,
}

enum Use {
    /// Any use of the name. `Harmless` takes one back that cannot change the text.
    Seen,
    Harmless,
    Changed,
    Append(Place),
    Replace(Place),
    Query(Span, Place),
}

#[derive(Default)]
struct Object {
    place: Place,
    seen: i32,
    changed: bool,
    writes: Vec<(Place, bool)>,
    queries: Vec<(Span, Place)>,
}

struct Uses<'e> {
    /// The calls that run a query, each with the index of its SQL argument.
    executors: &'e FxHashMap<Span, usize>,
    /// `None` is a name that does not hold a query object. The `u64` is the
    /// scope's own id, so a closing scope consumes only the uses recorded in it.
    scopes: Vec<(u64, FxHashMap<String, Option<usize>>)>,
    /// The parent of each scope id, for walking a use's chain.
    parents: FxHashMap<u64, u64>,
    next_scope: u64,
    objects: Vec<Object>,
    /// Uses of names that are declared further down, each with the scope it is in.
    early: FxHashMap<String, Vec<(u64, Use)>>,
    functions: Vec<u32>,
    loops: Vec<u32>,
}

/// What each call that names an object can rely on. A call that is missing names an
/// object whose text may have been replaced, or that was not followed.
pub(in crate::embedded) fn collect(
    program: &Program<'_>,
    executors: &FxHashMap<Span, usize>,
) -> FxHashMap<Span, Held> {
    let mut uses = Uses {
        executors,
        scopes: Vec::new(),
        parents: FxHashMap::default(),
        next_scope: 0,
        objects: Vec::new(),
        early: FxHashMap::default(),
        functions: vec![0],
        loops: Vec::new(),
    };
    uses.visit_program(program);
    let mut held = FxHashMap::default();
    let mut replaced = FxHashSet::default();
    for object in &uses.objects {
        for (span, place) in &object.queries {
            match object.held(place) {
                // One arm of a choice can be weaker than the other.
                Some(Held::Whole) => {
                    held.entry(*span).or_insert(Held::Whole);
                }
                Some(Held::Start) => {
                    held.insert(*span, Held::Start);
                }
                None => {
                    replaced.insert(*span);
                }
            }
        }
    }
    held.retain(|span, _| !replaced.contains(span));
    held
}

impl Object {
    fn held(&self, query: &Place) -> Option<Held> {
        if self.changed {
            return None;
        }
        let mut held = Held::Whole;
        if self.seen != 0 {
            held = Held::Start;
        }
        for (write, replaces) in &self.writes {
            if self.in_order(write, query) {
                continue;
            }
            if *replaces {
                return None;
            }
            held = Held::Start;
        }
        Some(held)
    }

    /// Whether the order of the code is the order in which both run: neither is in
    /// another function than the object, and no loop repeats both.
    fn in_order(&self, write: &Place, query: &Place) -> bool {
        let home = self.place.function;
        write.function == home
            && query.function == home
            && !(write.loops.iter())
                .any(|id| query.loops.contains(id) && !self.place.loops.contains(id))
    }
}
