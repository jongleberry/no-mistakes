use crate::text::byte_offset_to_line;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingIdentifier, BindingPattern, BlockStatement,
    CallExpression, CatchClause, Class, Expression, ForInStatement, ForOfStatement, ForStatement,
    ForStatementInit, ForStatementLeft, Function, FunctionBody, Program, Statement, StaticBlock,
    SwitchStatement, TSModuleBlock, TemplateLiteral, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::SourceType;
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

mod express;

include!("types.rs");
include!("visitor.rs");
include!("shadows.rs");
include!("routes.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod visitor_tests;
