//! Extracted per-file facts for `react-no-shared-pending-id`.

mod handlers;

pub(crate) use handlers::{ActionCall, ClearKind, HandlerFact, HandlerRowGuard, StateSet};
use no_mistakes_core::fx::FxHashMap;

#[derive(Default)]
pub(crate) struct FilePendingFacts {
    pub(crate) units: FxHashMap<String, UnitFacts>,
    /// Local binding -> `(specifier, imported name)`; `*` is a namespace.
    pub(crate) imports: FxHashMap<String, (String, String)>,
    pub(crate) exports: FxHashMap<String, Export>,
    pub(crate) aliases: FxHashMap<String, String>,
    pub(crate) stars: Vec<String>,
    /// Top-level/exported async helpers proven to perform only reads.
    pub(crate) read_only_fns: FxHashMap<String, bool>,
}

pub(crate) enum Export {
    Local(String),
    From(String, String),
    Namespace(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    Local(String),
    Import(String, String),
    Member(String, String, String),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UnitFacts {
    pub(crate) name: String,
    pub(crate) is_hook: bool,
    pub(crate) states: Vec<StateFact>,
    pub(crate) transitions: Vec<TransitionFact>,
    pub(crate) handlers: Vec<HandlerFact>,
    pub(crate) hook_calls: Vec<HookCall>,
    pub(crate) guards: Vec<RowGuard>,
    pub(crate) child_uses: Vec<ChildUse>,
    pub(crate) returns: Vec<ReturnSlot>,
    pub(crate) setter_escapes: Vec<SetterEscape>,
    pub(crate) has_opaque_return: bool,
    pub(crate) has_list_iteration: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SetterEscape {
    pub(crate) state_id: usize,
    pub(crate) line: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct StateFact {
    pub(crate) id: usize,
    pub(crate) line: usize,
    pub(crate) is_collection: bool,
    pub(crate) is_bool_only: bool,
    pub(crate) used_as_collection: bool,
    pub(crate) has_non_bool_write: bool,
    pub(crate) has_global_lock_in_ui: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TransitionFact {
    pub(crate) line: usize,
}

#[derive(Clone, Debug)]
pub(crate) enum ValueSource {
    LocalState(usize),
    LocalHandler(usize),
    HookSlot { call_id: usize, slot: SlotKey },
    WholeHook(usize),
    Prop(String),
    PropSlot { prop: String, slot: SlotKey },
    GlobalBusyOf(Box<ValueSource>),
    TransitionPending(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SlotKey {
    Named(String),
    Index(usize),
    Whole,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RowKey {
    Path(String, Vec<String>),
    Literal(String),
}

impl RowKey {
    pub(crate) fn fingerprint(&self) -> String {
        match self {
            Self::Path(root, props) if props.is_empty() => root.clone(),
            Self::Path(root, props) => format!("{root}.{}", props.join(".")),
            Self::Literal(v) => format!("lit:{v}"),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct HookCall {
    pub(crate) target: Target,
    pub(crate) line: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct RowGuard {
    pub(crate) line: usize,
    pub(crate) in_list: bool,
    pub(crate) kind: GuardKind,
    pub(crate) global_locked_sources: Vec<ValueSource>,
    pub(crate) action: Option<ActionCall>,
}

#[derive(Clone, Debug)]
pub(crate) enum GuardKind {
    EqRow {
        source: ValueSource,
        row_key: RowKey,
    },
    PropBool {
        prop: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ChildUse {
    pub(crate) target: Target,
    pub(crate) line: usize,
    pub(crate) in_list: bool,
    pub(crate) props: Vec<(String, PropVal)>,
}

#[derive(Clone, Debug)]
pub(crate) enum PropVal {
    Source(ValueSource),
    EqRow {
        source: ValueSource,
        row_key: RowKey,
        line: usize,
    },
    GlobalBusy(ValueSource),
    Action(ActionCall),
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct ReturnSlot {
    pub(crate) key: SlotKey,
    pub(crate) value: ValueSource,
}
