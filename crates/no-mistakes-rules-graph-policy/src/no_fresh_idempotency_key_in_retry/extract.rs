//! Per-file extraction orchestrator for `no-fresh-idempotency-key-in-retry`.

mod args;
mod body;
mod call_value;
mod callee;
mod calls;
mod decls;
mod expr;
mod functions;
mod guards;
mod headers;
mod keys;
mod lines;
mod module;
mod patterns;
mod walk;

use super::facts::{FileFacts, FnFacts, SymId, Target};
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::Program;
use oxc_semantic::{Semantic, SemanticBuilder};

pub(super) fn collect(
    source: &str,
    program: &Program<'_>,
    semantic: Option<&Semantic<'_>>,
) -> FileFacts {
    let mut facts = FileFacts::default();
    let has_content = !program.body.is_empty();
    if !has_content {
        return facts;
    }
    let built = semantic
        .is_none()
        .then(|| SemanticBuilder::new().build(program).semantic);
    let Some(semantic) = semantic.or(built.as_ref()) else {
        return facts;
    };
    let scoping = semantic.scoping();
    module::read_imports_exports(&program.body, &mut facts);

    facts.functions.push(FnFacts {
        line: 0,
        ..FnFacts::default()
    });
    let mut local_aliases: FxHashMap<SymId, Target> = FxHashMap::default();
    let mut ctx = body::ExtractCtx {
        facts: &mut facts,
        scoping,
        functions: FxHashMap::default(),
        frame: Default::default(),
        binding_objects: Default::default(),
        header_objects: Default::default(),
        receivers: FxHashMap::default(),
        local_aliases: &mut local_aliases,
    };
    oxc_ast_visit::Visit::visit_program(&mut ctx, program);
    lines::finish_lines(source, &mut facts);
    facts
}
