//! Static string values of JSX expressions, found by symbol so that a parameter
//! or an inner binding never takes the value of an outer name.

mod always;
mod binding;
#[cfg(test)]
mod binding_tests;
mod export_cache;
mod exports;
mod expression;
mod imports;
mod key;
mod leaves;
mod map_writes;
mod members;
mod object;
mod origin;
mod returns;
mod sources;
mod writes;

#[cfg(test)]
mod tests;

pub use crate::facts::static_exports::{Access, StaticValue};
pub use export_cache::StaticExportCache;
pub use exports::collect_static_export_values;
pub(super) use imports::{resolve, ImportSource};
pub use imports::{resolve_deferred_import, DeferredValues};

use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::Program;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_syntax::symbol::SymbolId;
use std::cell::{OnceCell, RefCell};
use std::path::Path;
use std::rc::Rc;

/// One parsed file. Its symbols are built once, and only when a value needs them.
pub struct FileValues<'a> {
    path: &'a Path,
    pub(crate) program: &'a Program<'a>,
    /// The request's symbols for this file, when it already built them.
    prepared: Option<&'a Semantic<'a>>,
    built: OnceCell<Semantic<'a>>,
    /// Writes are facts of the source, so each name is scanned once.
    writes: RefCell<FxHashMap<SymbolId, Rc<writes::Writes<'a>>>>,
    map_writes: OnceCell<map_writes::MapWrites>,
}

impl<'a> FileValues<'a> {
    pub fn new(path: &'a Path, program: &'a Program<'a>) -> Self {
        Self::with_prepared(path, program, None)
    }

    pub fn with_prepared(
        path: &'a Path,
        program: &'a Program<'a>,
        prepared: Option<&'a Semantic<'a>>,
    ) -> Self {
        Self {
            path,
            program,
            prepared,
            built: OnceCell::new(),
            writes: RefCell::default(),
            map_writes: OnceCell::new(),
        }
    }

    /// A name for one position in this file.
    fn place(&self, offset: u32) -> String {
        format!("{}:{offset}", self.path.display())
    }

    pub(crate) fn semantic(&self) -> &Semantic<'a> {
        self.prepared.unwrap_or_else(|| {
            self.built.get_or_init(|| {
                SemanticBuilder::new()
                    .with_build_nodes(true)
                    .build(self.program)
                    .semantic
            })
        })
    }

    fn writes(&self, symbol: SymbolId) -> Rc<writes::Writes<'a>> {
        self.writes
            .borrow_mut()
            .entry(symbol)
            .or_insert_with(|| Rc::new(writes::of(self.semantic(), symbol)))
            .clone()
    }
}

/// Values of `(specifier, exported name)` read the way `Access` says.
type Import<'r> = dyn Fn(&str, &str, &Access) -> Vec<StaticValue> + 'r;

struct Resolver<'r, 'a> {
    file: &'r FileValues<'a>,
    import: &'r Import<'r>,
    /// Ends cycles such as `const a = b; const b = a`.
    visiting: Vec<(SymbolId, Access)>,
    /// Finished reads of one top-level query, so a call graph is walked once and
    /// not once per path. A result found inside a cycle can be partial while the
    /// query's own result has every string, so `fresh` clears it between queries.
    memo: FxHashMap<(SymbolId, Access), (Vec<StaticValue>, bool)>,
    /// Set when the current read met something it cannot turn into strings, so
    /// there may be values it does not have. A cycle is not such a gap.
    gap: bool,
}

impl<'r, 'a> Resolver<'r, 'a> {
    fn new(file: &'r FileValues<'a>, import: &'r Import<'r>) -> Self {
        Self {
            file,
            import,
            visiting: Vec::new(),
            memo: FxHashMap::default(),
            gap: false,
        }
    }

    /// A read that has no strings to give.
    fn unread(&mut self) -> Vec<StaticValue> {
        self.gap = true;
        Vec::new()
    }

    /// Starts a new top-level query.
    fn fresh(&mut self) -> &mut Self {
        self.memo.clear();
        self.gap = false;
        self
    }
}
