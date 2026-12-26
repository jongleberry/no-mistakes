//! Whether a `const` object still holds what its literal gave it.
//!
//! `const last = { query: null }` replaces nothing once `last.query = inner` ran,
//! or once a function that got `last` changed it.

mod scan;

use crate::fx::FxHashMap;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_span::Span;
use scan::Scan;

/// The uses of each `const` object literal, by the start of its name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectChanges(FxHashMap<u32, Uses>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Uses {
    /// A property is assigned or deleted somewhere, or another module has it.
    changed: bool,
    uses: Vec<Use>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Use {
    start: u32,
    /// Runs once for the object: in no loop or function that starts after it.
    once: bool,
    /// Handed to a call, a variable or another object, which may change it.
    given: bool,
}

impl ObjectChanges {
    /// Whether nothing can have changed the object before its use at `at`.
    pub(super) fn settled_at(&self, declared: u32, at: u32) -> bool {
        let Some(object) = self.0.get(&declared).filter(|object| !object.changed) else {
            return false;
        };
        let mut given = object.uses.iter().filter(|other| other.given);
        // A use that repeats, or runs at another time, can follow every other one.
        if object.uses.iter().any(|own| own.start == at && own.once) {
            given.all(|other| other.once && other.start >= at)
        } else {
            given.next().is_none()
        }
    }

    /// Whether a property is assigned or deleted, or the object is exported.
    pub(in crate::embedded::walk) fn directly_changed(&self, declared: u32) -> bool {
        self.0.get(&declared).is_none_or(|object| object.changed)
    }

    /// Whether the object is unchanged at every use.
    pub(super) fn settled(&self, declared: u32) -> bool {
        self.0.get(&declared).is_some_and(|object| {
            !object.changed
                && object
                    .uses
                    .iter()
                    .all(|own| self.settled_at(declared, own.start))
        })
    }
}

struct Declared<'a> {
    name: &'a str,
    start: u32,
    block: Span,
    exported: bool,
}

struct Found {
    start: u32,
    repeated: Span,
    given: bool,
}

pub(super) fn object_changes(program: &Program<'_>) -> ObjectChanges {
    let mut scan = Scan::of(program.span);
    scan.visit_program(program);
    let Scan {
        declared,
        uses,
        changed,
        ..
    } = scan;
    // A `const` is only visible in its block. Another binding of the same name in
    // there counts as the object, which can only make it look changed.
    let objects = declared.iter().map(|object| {
        let inside = |start: u32| object.block.start <= start && start < object.block.end;
        let assigned = changed.get(object.name).into_iter().flatten();
        let named = uses.get(object.name).into_iter().flatten();
        let uses = named
            .filter(|found| inside(found.start))
            .map(|found| Use {
                start: found.start,
                once: found.repeated.start <= object.start && object.start < found.repeated.end,
                given: found.given,
            })
            .collect();
        let changed = object.exported || assigned.copied().any(inside);
        (object.start, Uses { changed, uses })
    });
    ObjectChanges(objects.collect())
}
