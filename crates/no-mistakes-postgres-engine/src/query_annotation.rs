//! Prepared syntax of a leading query annotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadProof {
    Literal,
    Missing,
    Unproven,
}

mod coverage;
mod exports;
mod expressions;
pub mod heads;
mod mapped_arguments;
#[cfg(any(test, feature = "test-instrumentation"))]
mod proof_walk;
pub mod statements;
pub(crate) mod trust;

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct QueryAnnotationFileFacts {
    pub in_scope: Option<bool>,
    pub precise_records: bool,
    pub array_prototype_exposed: bool,
    pub globals: BTreeMap<String, Expr>,
    pub roots: Vec<Step>,
    pub unmodeled_calls: Vec<Expr>,
    pub branch_calls: crate::fx::FxHashSet<(u32, u32)>,
    pub trusted_tags: BTreeSet<String>,
    pub parameterized_tags: BTreeSet<String>,
    pub legacy_tag_spans: BTreeMap<String, u32>,
    pub raw_tag_reassigned: bool,
    pub mapped_arguments: crate::fx::FxHashSet<u32>,
    pub calls: BTreeMap<(u32, u32), Option<String>>,
    pub proven_call_prefixes: crate::fx::FxHashSet<(u32, u32)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Expr {
    Number(i64),
    Boolean(bool),
    Primitive,
    Unknown,
    Unsupported,
    Text(String),
    Name(String),
    Template(Vec<Expr>),
    Tagged(String, Vec<Expr>, Vec<Expr>),
    Await(Box<Expr>),
    Spread(Box<Expr>),
    Index(Box<Expr>, usize),
    Member(Box<Expr>, String),
    ComputedMember(Box<Expr>, Box<Expr>),
    OpaqueCallback(Box<Expr>),
    Append(Box<Expr>, Box<Expr>),
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        start: u32,
        end: u32,
    },
    ModuleLoad(String),
    Function(std::sync::Arc<Function>),
    // Child references/effects do not describe the expression's runtime result.
    Children(Vec<Expr>),
    Container(Vec<Expr>),
    Array(Vec<Expr>),
    Object(Vec<Expr>),
    // Static init-only properties retain their names for exact member reads.
    Record(Vec<Expr>, Vec<String>),
    Sequence(Vec<Expr>),
    Discard(Box<Expr>),
    Alternatives(Vec<Expr>),
    Flow(Vec<Step>),
    Binary(String, Box<Expr>, Box<Expr>),
    Opaque(Vec<Expr>),
    // Preserve annotation-only opaque children beside the precise call summary.
    OptionalCall {
        call: Box<Expr>,
        children: Vec<Expr>,
    },
    OpaqueWrite {
        children: Vec<Expr>,
        targets: Vec<String>,
    },
    SlotWrite {
        receiver: Box<Expr>,
        index: usize,
        value: Box<Expr>,
    },
    Delete(Vec<Expr>, DeleteKey),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeleteKey {
    Index(usize),
    Named,
    Dynamic,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
    pub start: u32,
    pub params: Vec<String>,
    pub body: Vec<Step>,
    pub supported: bool,
    pub asynchronous: bool,
    pub arrow: bool,
    pub self_name: Option<String>,
    pub append_callback: Option<std::sync::Arc<AppendCallback>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppendCallback {
    pub payload: usize,
    pub body: Vec<Step>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    Reserve(Vec<String>),
    Hoisted(String, Expr),
    Var(String),
    Bind(String, Expr),
    Append(String, Expr),
    Branch(Expr, Vec<Step>, Vec<Step>),
    Effect(Expr),
    Return(Expr),
    Unsupported,
    PotentialCalls(Vec<(u32, u32)>),
}

pub fn collect(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    options: &super::EmbeddedSqlOptions,
) -> QueryAnnotationFileFacts {
    statements::collect(program, source, options)
}

impl QueryAnnotationFileFacts {
    pub fn trusts_loop_tag(&self, name: &str) -> bool {
        self.trusted_tags.contains(name)
    }
}

pub mod evaluate;
pub mod module_ids;
pub mod modules;
mod progress;
pub mod project;
pub type FailedSqlSources = std::collections::BTreeSet<std::path::PathBuf>;

#[cfg(test)]
mod test_observer;

/// Share the same write proof with consumers that only receive value flow.
pub fn mark_member_tags(
    program: &oxc_ast::ast::Program<'_>,
    flow: &mut no_mistakes_ts_facts::extract::ValueFlowFacts,
) {
    if flow.tagged_templates.is_empty() {
        return;
    }
    let mut writes = None;
    for call in &flow.calls {
        if !call.source_callee.contains('.') {
            continue;
        }
        if let Some(info) = flow.tagged_templates.get_mut(&(call.offset, call.end)) {
            info.member_unchanged = crate::embedded::tags::unchanged(
                &call.source_callee,
                writes.get_or_insert_with(|| trust::tag_writes(program)),
            );
        }
    }
}
