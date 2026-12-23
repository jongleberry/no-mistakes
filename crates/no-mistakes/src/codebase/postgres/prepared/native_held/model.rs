//! Language-agnostic IR for native held PostgreSQL client analysis.
use std::rc::Rc;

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

#[derive(Clone, Debug)]
pub(crate) struct ModuleIr {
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
        handlers: Vec<Vec<StmtIr>>,
        /// Whether some handler accepts every error, so none leaves the statement uncaught.
        catches_all: bool,
        /// Whether an error can leave the state from the end of `body`.
        end_can_throw: bool,
        else_body: Vec<StmtIr>,
        finally_body: Vec<StmtIr>,
    },
    Unanalyzable {
        line: usize,
        callee: String,
    },
    /// A Swift `throw` or code marked `try`: an error can leave the state from before it.
    MayThrow,
    Return,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BindingKind {
    Pool,
    NonPool,
    Unknown,
}

pub(super) fn push_binding_fallback(
    target: Option<String>,
    kind: BindingKind,
    out: &mut Vec<StmtIr>,
) {
    if let Some(binding) = target {
        let stmt = match kind {
            BindingKind::Pool => StmtIr::OpaquePool { binding },
            BindingKind::NonPool => StmtIr::NonPool { binding },
            BindingKind::Unknown => StmtIr::Clobber { binding },
        };
        out.push(stmt);
    }
}
