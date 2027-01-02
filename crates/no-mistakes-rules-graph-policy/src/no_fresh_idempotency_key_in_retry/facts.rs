//! Compact per-file AST and semantic facts for `no-fresh-idempotency-key-in-retry`.

use no_mistakes_core::fx::{FxHashMap, FxHashSet};

pub(super) type FnId = usize;
pub(super) type SymId = u32;

#[derive(Default)]
pub(super) struct FileFacts {
    pub(super) client_requests: Vec<SymId>,
    pub(super) imports: FxHashMap<String, (String, String)>,
    pub(super) exports: FxHashMap<String, Export>,
    pub(super) call_results: FxHashSet<SymId>,
    pub(super) wrapped: FxHashMap<String, Vec<Target>>,
    pub(super) stars: Vec<String>,
    pub(super) module_aliases: FxHashMap<String, Target>,
    pub(super) module_fns: FxHashMap<String, FnId>,
    pub(super) functions: Vec<FnFacts>,
    pub(super) local_fns: FxHashMap<SymId, FnId>,
    pub(super) mutated_params: FxHashSet<SymId>,
}

#[derive(Clone, Debug)]
pub(super) enum Export {
    Local(String),
    From(String, String),
    Namespace(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Immediate(FnId),
    Local(SymId),
    Global(String),
    Import {
        specifier: String,
        imported: String,
        member_path: Vec<String>,
    },
    ModuleLocal {
        name: String,
        member_path: Vec<String>,
    },
}

#[derive(Clone, Debug, Default)]
pub(super) struct FnFacts {
    pub(super) parent: Option<FnId>,
    pub(super) name: Option<String>,
    pub(super) line: usize,
    pub(super) is_arrow: bool,
    pub(super) reads_arguments: bool,
    pub(super) mutated_arguments: bool,
    pub(super) defaults: Vec<DefaultSite>,
    pub(super) params: Vec<Parameter>,
    pub(super) locals: FxHashMap<SymId, LocalBinding>,
    pub(super) outer_writes: Vec<OuterWrite>,
    pub(super) calls: Vec<CallFact>,
    pub(super) key_writes: Vec<KeyWrite>,
    pub(super) returns: Vec<ExprFact>,
    pub(super) producer_escapes: Vec<EscapeFact>,
}

#[derive(Clone, Debug)]
pub(super) struct Parameter {
    pub(super) index: usize,
    pub(super) rest: bool,
    pub(super) symbol: SymId,
    pub(super) projection: Projection,
    pub(super) rest_exclusions: Option<FxHashSet<String>>,
}

#[derive(Clone, Debug)]
pub(super) struct DefaultSite {
    pub(super) range: std::ops::Range<u32>,
    pub(super) index: usize,
    pub(super) rest: bool,
    pub(super) local: Option<ExprFact>,
    pub(super) projection: Projection,
}

#[derive(Clone, Debug)]
pub(super) struct Projection {
    pub(super) path: Vec<Option<String>>,
    pub(super) defaults: Vec<(usize, ExprFact)>,
}

#[derive(Clone, Debug)]
pub(super) enum LocalBinding {
    Expr { expr: ExprFact, offset: u32 },
    Fn(FnId),
    Uninitialized,
}

#[derive(Clone, Debug)]
pub(super) struct OuterWrite {
    pub(super) symbol: SymId,
    pub(super) value: ExprFact,
    pub(super) kind: WriteKind,
    pub(super) offset: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LazyTest {
    Falsy,
    Nullish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WriteKind {
    Unconditional,
    Lazy(LazyTest),
    GuardedLazy,
    Conditional,
}

#[derive(Clone, Debug)]
pub(super) struct CallFact {
    pub(super) callee: Target,
    pub(super) args: Vec<ArgFact>,
    pub(super) line: usize,
    pub(super) conditional: bool,
    pub(super) offset: u32,
    pub(super) immediate_callbacks: Vec<Target>,
}

#[derive(Clone, Debug)]
pub(super) enum ArgFact {
    Expr(ExprFact),
    Spread(ExprFact),
    Callback(FnId),
    ConditionalCallbacks(Vec<FnId>),
    Missing,
}

#[derive(Clone, Debug)]
pub(super) struct KeyWrite {
    pub(super) offset: u32,
    pub(super) kind: KeyWriteKind,
    pub(super) value: ExprFact,
    pub(super) line: usize,
    pub(super) sink: Option<String>,
    pub(super) member: Option<(SymId, u32)>,
    pub(super) lazy: bool,
    pub(super) uncertain: bool,
}

#[derive(Clone, Debug)]
pub(super) enum KeyWriteKind {
    Field(String),
    Header(String),
    OpaqueHeaders,
    DynamicField,
    DynamicHeader,
    Spread(ExprFact),
}

#[derive(Clone, Debug)]
pub(super) struct EscapeFact {
    pub(super) target: Target,
    pub(super) line: usize,
}

#[derive(Clone, Debug)]
pub(super) enum ExprFact {
    Call {
        callee: Target,
        args: Vec<ExprFact>,
        spread: Option<usize>,
        line: usize,
    },
    CallbackArg {
        callee: Target,
        value: Box<ExprFact>,
        line: usize,
    },
    Binding {
        symbol: SymId,
        prop: Option<String>,
        offset: u32,
    },
    Arguments(Option<usize>),
    TargetRef(Target),
    Derived(Vec<ExprFact>),
    Conditional(Vec<ExprFact>),
    NullishFallback {
        primary: Box<ExprFact>,
        fallback: Box<ExprFact>,
    },
    FnRef(FnId),
    Undefined,
    Null,
    Falsy,
    Defined,
    Object(Vec<(String, ExprFact)>),
    Opaque(Vec<ExprFact>),
    OpaqueContainer(Box<ExprFact>),
    Unknown,
}
