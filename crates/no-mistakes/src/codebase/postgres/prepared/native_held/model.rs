//! Language-agnostic IR for native held PostgreSQL client analysis.
use std::{collections::BTreeSet, rc::Rc};
mod binding;
mod call;
mod handler;
mod handoff;
mod site;
pub(super) use binding::{push_binding_fallback, BindingKind};
pub(crate) use call::CallIr;
pub(crate) use handler::Handler;
pub(crate) use handoff::{Effect, Handoffs, Param, Requests};
pub(crate) use site::{Site, SiteKind};

/// Separates the name of a variable from the place that declares it, where a scope hides names.
pub(super) const SCOPED: char = '#';

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NativeLang {
    Go,
    CSharp,
    Swift,
    Python,
}

impl NativeLang {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Go => "Go",
            Self::CSharp => "C#",
            Self::Swift => "Swift",
            Self::Python => "Python",
        }
    }

    pub(crate) fn driver_name(self) -> &'static str {
        match self {
            Self::Go => "pgxpool",
            Self::CSharp => "Npgsql",
            Self::Swift => "PostgresNIO",
            Self::Python => "psycopg/asyncpg",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModuleIr {
    /// Without a driver, a receiver of unknown type is no evidence of a pool.
    pub imports_driver: bool,
    pub init: Vec<StmtIr>,
    pub funcs: Vec<FuncIr>,
    /// Go only: what the functions of the package do with a connection that they receive.
    pub handoffs: Handoffs,
}

#[derive(Clone, Debug)]
pub(crate) struct FuncIr {
    pub name: String,
    pub pool_params: Vec<(String, Option<usize>)>,
    pub shadowed_params: Vec<String>,
    pub body: Vec<StmtIr>,
}

#[derive(Clone, Debug)]
pub(crate) enum StmtIr {
    NewPool {
        binding: String,
    },
    OpaquePool {
        binding: String,
    },
    NonPool {
        binding: String,
    },
    GoBeginReceiver {
        binding: String,
        result: BindingKind,
    },
    Copy {
        binding: String,
        source: String,
    },
    Clobber {
        binding: String,
    },
    /// `binding` is a new Go variable. Until its value is known, a file with a driver reads it like
    /// `outer`, the name that it hides. Its pools and those in its fields are proven only where
    /// `keeps_pools` is set: for a `range` variable or a declaration without a value.
    Hide {
        binding: String,
        outer: Option<String>,
        keeps_pools: bool,
    },
    /// The new variable `binding` is in scope from here, with the known fields of `source`.
    Declare {
        binding: String,
        source: Option<String>,
    },
    Acquire {
        line: usize,
        callee: String,
        pool: String,
        binding: Option<String>,
        scoped_to_block: bool,
        requires_pool_release: bool,
        requires_await_release: bool,
    },
    CreateClosed {
        binding: String,
        pool: String,
        scoped_to_block: bool,
    },
    OpenClosed {
        line: usize,
        callee: String,
        handle: String,
    },
    PoolQuery {
        line: usize,
        callee: String,
        pool: String,
    },
    Release {
        handle: String,
        pool: Option<String>,
        awaited: bool,
    },
    /// The path is taken only when `handle` holds no connection.
    Absent {
        handle: String,
    },
    /// The checkout of `handle` may have failed on this path, or been released already.
    MaybeAbsent {
        handle: String,
    },
    /// The checkout of `handle` escaped into a field, composite literal or closure, where its
    /// release can no longer be followed.
    Escaped {
        handle: String,
    },
    /// The return that follows leaves these names nil, which the deferred bodies can see.
    ReturnsNil {
        names: BTreeSet<String>,
    },
    /// Runs `body` when the enclosing `defer` scope exits.
    Defer {
        body: Rc<[StmtIr]>,
    },
    ScopedAcquire {
        line: usize,
        callee: String,
        pool: String,
        binding: Option<String>,
        body: Vec<StmtIr>,
        propagates_return: bool,
    },
    Block {
        body: Vec<StmtIr>,
        runs_defers: bool,
        propagates_return: bool,
    },
    Call(CallIr),
    /// A Go call lowered to something else (acquire, query, release, computed) that still passes
    /// argument names which may be held connections.
    Handoff {
        args: Vec<String>,
    },
    /// A call that does I/O and takes no pool, whatever its arguments are called.
    PackageIo(CallIr),
    /// What follows runs in a goroutine, up to `GoroutineEnd`.
    GoroutineStart,
    GoroutineEnd,
    Branch {
        arms: Vec<Vec<StmtIr>>,
        exhaustive: bool,
    },
    Loop {
        body: Vec<StmtIr>,
    },
    Try {
        body: Vec<StmtIr>,
        /// Whether `defer` bodies run when `body` ends, as in a Swift `do`.
        runs_defers: bool,
        handlers: Vec<Handler>,
        /// Whether an error can leave the state from the end of `body`.
        end_can_throw: bool,
        else_body: Vec<StmtIr>,
        finally_body: Vec<StmtIr>,
    },
    Unanalyzable {
        line: usize,
        callee: String,
    },
    /// An error can leave the state from before this point.
    MayThrow,
    /// Nothing shows whether an error can leave here, such as a property read.
    Undecided,
    /// A `raise` or `throw`: an error always leaves here.
    Throw,
    Return,
}
