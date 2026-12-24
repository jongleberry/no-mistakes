//! Language-agnostic IR for native held PostgreSQL client analysis.
use std::collections::BTreeSet;
use std::rc::Rc;

mod binding;
mod handler;
pub(super) use binding::{push_binding_fallback, BindingKind};
pub(crate) use handler::Handler;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SiteKind {
    HeldPoolQuery,
    External {
        modules: Vec<String>,
        passes_held_pool: bool,
    },
    UnresolvedHelper,
    UncertainPool,
    /// An acquisition from an unknown pool while no connection is held.
    UnprovenAcquisition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub lang: NativeLang,
    pub line: usize,
    pub callee: String,
    pub kind: SiteKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModuleIr {
    /// Without a driver, a receiver of unknown type is no evidence of a pool.
    pub imports_driver: bool,
    pub init: Vec<StmtIr>,
    pub funcs: Vec<FuncIr>,
}

#[derive(Clone, Debug)]
pub(crate) struct FuncIr {
    pub name: String,
    pub pool_params: Vec<(String, Option<usize>)>,
    pub shadowed_params: Vec<String>,
    pub body: Vec<StmtIr>,
}

#[derive(Clone, Debug)]
pub(crate) struct CallIr {
    pub line: usize,
    pub callee: String,
    pub local_name: Option<String>,
    pub external_modules: Vec<String>,
    pub arg_names: Vec<Option<String>>,
    pub kw_args: Vec<(String, Option<String>)>,
}

impl CallIr {
    pub(super) fn passed_names(&self) -> impl Iterator<Item = &String> {
        let kw_args = self.kw_args.iter().filter_map(|(_, value)| value.as_ref());
        self.arg_names.iter().flatten().chain(kw_args)
    }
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
    Copy {
        binding: String,
        source: String,
    },
    Clobber {
        binding: String,
    },
    /// `binding` is a new Go variable: it has the fields of `source`, or none that are known.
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
    /// The path may be one where the checkout of `handle` failed.
    MaybeAbsent {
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
    Branch {
        arms: Vec<Vec<StmtIr>>,
        exhaustive: bool,
    },
    Loop {
        body: Vec<StmtIr>,
    },
    Try {
        body: Vec<StmtIr>,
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
