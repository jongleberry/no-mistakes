//! Owned receiver annotations survive the AST pass. Only named imports need
//! the request's resolver, and every union branch must prove the same path.
use super::EmbeddedSqlOptions;
use oxc_ast::ast::TSType;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
mod callable;
mod parameters;
pub(crate) mod text;
use callable::Step;
pub use text::NamedQueryText;
mod declared;
mod infer;
mod overloads;
pub(crate) use overloads::MethodCall;
use overloads::Signature;
mod prove;
mod qualified;
mod shadow;
mod syntax;
mod types;
mod values;
pub(crate) use infer::Derived;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    /// A configured executor type, with the module and name it was imported by.
    Executor(String, String),
    Name(String),
    Applied(String),
    Qualified(String, String),
    Readonly(Box<Type>),
    Import(String, String),
    Object(BTreeMap<String, Type>, bool, Vec<Type>, bool),
    Optional(Box<Type>),
    Union(Vec<Type>),
    Intersection(Vec<Type>),
    Promise(Box<Type>),
    /// The declared signatures (arity bounds and return type) of one method, one per overload.
    Method(Vec<Signature>),
    Function(Vec<Type>, Box<Type>),
    Project(Box<Type>, Step),
    /// The result of calling `base.method()`, awaited or not.
    Call(Box<Type>, MethodCall, bool),
    Generic(&'static str),
    Gap(&'static str),
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Module {
    defaults: BTreeMap<String, String>,
    default_members: BTreeMap<String, Type>,
    values: BTreeMap<String, Type>,
    value_exports: BTreeMap<String, String>,
    value_stars: Vec<String>,
    names: BTreeMap<String, Type>,
    exports: BTreeMap<String, String>,
    stars: Vec<String>,
    /// Local configured executor names: entry exports, owned, and forwarded declarations.
    executors: BTreeSet<String>,
    /// Top-level type bindings outside `names` (generics, enums, non-named imports).
    shadowed_types: BTreeSet<String>,
}

#[derive(Default, Debug)]
pub(crate) struct Parameters {
    pub module: std::sync::Arc<Module>,
    annotations: BTreeMap<u32, Type>,
    pub shadows: Vec<(String, oxc_span::Span)>,
    pub derived: Derived,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request(Vec<Requirement>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Requirement {
    ty: Type,
    path: Vec<String>,
    pub reason: Option<&'static str>,
    pub(crate) absent_ok: bool,
    pub(crate) configured_executor_key: bool,
}

impl Parameters {
    pub(crate) fn tracks_identity(&self, start: u32) -> bool {
        self.contains(start) || self.derived.constructed.contains(&start)
    }
    pub(crate) fn contains(&self, start: u32) -> bool {
        self.annotations.contains_key(&start)
    }

    pub(crate) fn request(&self, start: u32, path: Vec<String>) -> Option<Request> {
        Some(Request(vec![self.requirement(start, path)?]))
    }

    pub(crate) fn requirement(&self, start: u32, path: Vec<String>) -> Option<Requirement> {
        Some(Requirement {
            ty: self.annotations.get(&start)?.clone(),
            path,
            reason: None,
            absent_ok: false,
            configured_executor_key: false,
        })
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub module: std::sync::Arc<Module>,
    pub factory_wrappers: std::collections::BTreeSet<String>,
    pub choices: BTreeMap<u32, Choice>,
    /// Call sequences that require a named value export proof.
    pub named_calls: BTreeMap<u32, ((u32, u32), super::EmbeddedSqlCall)>,
    /// Rollback flow for calls awaiting executor proof, indexed by source span.
    pub rollback:
        BTreeMap<(u32, u32), crate::explain_write_rollback::embedded::EmbeddedExplainRollback>,
    pub named_text: BTreeMap<u32, NamedQueryText>,
    pub forwarded_factories: std::collections::BTreeSet<u32>,
    pub requests: BTreeMap<u32, Request>,
    pub read_proofs: BTreeMap<u32, Vec<bool>>,
    pub proven: std::collections::BTreeSet<u32>,
}

fn is_nullish(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) | TSType::TSVoidKeyword(_) => true,
        TSType::TSParenthesizedType(inner) => is_nullish(&inner.type_annotation),
        TSType::TSUnionType(union) => union.types.iter().all(is_nullish),
        _ => false,
    }
}

impl Request {
    /// An imported intersection member may resolve to an opaque type.
    /// Only finish a proof here if it never needed the project resolver.
    pub(crate) fn proven_locally(&self, module: &Module) -> bool {
        let external = std::cell::Cell::new(false);
        self.prove(
            Path::new(""),
            module,
            &|_, _, _| {
                external.set(true);
                None
            },
            &|_| None,
        )
        .is_ok()
            && !external.get()
    }

    pub(crate) fn requires_strict_proof(&self) -> bool {
        self.0.iter().any(|item| {
            matches!(
                item.ty,
                Type::Union(_)
                    | Type::Optional(_)
                    | Type::Intersection(_)
                    | Type::Readonly(_)
                    | Type::Applied(_)
                    | Type::Generic(_)
            )
        })
    }
}

pub(crate) type ReadKey = (u32, Option<u32>);

/// Owners within a group are alternatives. Every callable arm needs a proof.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    // A write to a parent object can supply several distinct property reads.
    // Keep the original read and every reaching replacement in request order.
    pub(crate) reads: BTreeMap<ReadKey, Requirement>,
    pub(crate) evidence: bool,
    pub(crate) gap: Option<&'static str>,
    pub(crate) groups: BTreeMap<Vec<u32>, &'static str>,
}

impl Choice {
    pub(crate) fn request(&self) -> Request {
        Request(self.reads.values().cloned().collect())
    }

    pub(crate) fn known(gap: Option<&'static str>) -> Self {
        Self {
            evidence: true,
            gap,
            ..Self::default()
        }
    }

    pub(crate) fn relative(owners: Vec<u32>) -> Self {
        Self {
            groups: BTreeMap::from([(owners, "unresolved relative executor")]),
            ..Self::default()
        }
    }
}
