use super::CollectedOrigins;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

mod csp_scope;
mod csp_strings;
mod header_name;
mod header_scope;
mod held;
mod jsx;
mod registries;
mod scopes;
pub(super) use csp_strings::{has_overlapping_directives, is_static_csp_policy_string};
pub(super) use header_name::HeaderKind;
pub(super) mod url;
mod visit;
mod visit_scopes;

use held::Held;
use registries::ConstArrays;
use scopes::LexicalScopes;

pub fn collect(program: &Program<'_>, source: &str, path: &Path) -> CollectedOrigins {
    let arrays = Arc::new(ConstArrays::build(program, path));
    let (scopes, finite_exports) = LexicalScopes::build_module(program, path);
    let held = Held::build(program, source, &scopes);
    let mut visitor = OriginVisitor {
        source,
        collected: CollectedOrigins::default(),
        csp_depth: 0,
        in_csp_fn: false,
        resolved_bindings: HashSet::new(),
        arrays: Arc::clone(&arrays),
        scopes,
        held,
    };
    visitor.visit_program(program);
    visitor.collected.const_string_exports = arrays.exported_strings();
    visitor.collected.const_finite_string_exports = finite_exports;
    visitor.collected
}

struct OriginVisitor<'a> {
    source: &'a str,
    collected: CollectedOrigins,
    csp_depth: usize,
    in_csp_fn: bool,
    resolved_bindings: HashSet<String>,
    arrays: Arc<ConstArrays>,
    scopes: LexicalScopes,
    held: Held,
}
