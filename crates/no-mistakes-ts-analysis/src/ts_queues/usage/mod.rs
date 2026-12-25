use crate::text::byte_offset_to_line;
mod bulk;
mod model;
mod processors;
mod root_binding;
use bulk::bulk_job_names;
pub use model::{EnqueueCall, QueueUsage, WorkerDeclaration};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, IdentifierReference, ImportDeclarationSpecifier,
    NewExpression, Program, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, Semantic, SemanticBuilder};
use oxc_span::SourceType;
use processors::ProcessorImports;
use std::cell::OnceCell;
use std::collections::HashMap;
include!("types.rs");
include!("visitor.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
