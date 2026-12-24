//! Static string values of JSX expressions, found by symbol so that a parameter
//! or an inner binding never takes the value of an outer name.

mod binding;
mod exports;
mod expression;
mod imports;
mod leaves;
mod object;
mod returns;
mod writes;

#[cfg(test)]
mod tests;

pub use crate::facts::static_exports::Access;
pub use exports::collect_static_export_values;
pub(super) use imports::{resolve, ImportSource};
pub use imports::{resolve_deferred_import, DeferredValues};

use oxc_ast::ast::Program;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_syntax::symbol::SymbolId;
use std::cell::OnceCell;

/// One parsed file. Its symbols are built once, and only when a value needs them.
pub struct FileValues<'a> {
    pub(super) program: &'a Program<'a>,
    semantic: OnceCell<Semantic<'a>>,
}

impl<'a> FileValues<'a> {
    pub fn new(program: &'a Program<'a>) -> Self {
        Self {
            program,
            semantic: OnceCell::new(),
        }
    }

    fn semantic(&self) -> &Semantic<'a> {
        self.semantic.get_or_init(|| {
            SemanticBuilder::new()
                .with_build_nodes(true)
                .build(self.program)
                .semantic
        })
    }
}

/// Values of `(specifier, exported name)` read the way `Access` says.
type Import<'r> = dyn Fn(&str, &str, &Access) -> Vec<String> + 'r;

struct Resolver<'r, 'a> {
    file: &'r FileValues<'a>,
    import: &'r Import<'r>,
    /// Ends cycles such as `const a = b; const b = a`.
    visiting: Vec<(SymbolId, Access)>,
}

impl<'r, 'a> Resolver<'r, 'a> {
    fn new(file: &'r FileValues<'a>, import: &'r Import<'r>) -> Self {
        Self {
            file,
            import,
            visiting: Vec::new(),
        }
    }
}
