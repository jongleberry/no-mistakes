pub mod calls;
pub mod router;

pub use calls::TrpcCallFact;
pub use calls::{finish_trpc_calls, procedure_path_from_call};
pub use router::extract_trpc_router_from_program;

use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

// Imports and exports use module names. Nested symbols need a file-local key
// that cannot collide with a JavaScript identifier.
fn binding_key(scope: Option<&Scoping>, name: &str, symbol: Option<SymbolId>) -> String {
    if let Some((scope, symbol)) = scope.zip(symbol) {
        if scope.symbol_scope_id(symbol) != scope.root_scope_id() {
            return format!("{name}@{}", scope.symbol_span(symbol).start);
        }
    }
    name.into()
}

fn reference_key(scope: Option<&Scoping>, id: &oxc_ast::ast::IdentifierReference<'_>) -> String {
    let symbol = scope
        .zip(id.reference_id.get())
        .and_then(|(s, r)| s.get_reference(r).symbol_id());
    binding_key(scope, id.name.as_str(), symbol)
}
