use crate::embedded::EmbeddedSqlCall;
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorSlot {
    Positional(usize),
    OptionProperty(usize, String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorOrigin {
    Param(usize),
    /// `.query` member of parameter `usize`: matches either a positional
    /// transaction object (`tx.query(...)`) or an options object's `query`
    /// property (`opts.query(...)`).
    ParamQueryMember(usize),
    ParamProp(usize, String),
}

impl ExecutorOrigin {
    pub fn matches_direct(&self, slot: &ExecutorSlot) -> bool {
        match (self, slot) {
            (Self::Param(param), ExecutorSlot::Positional(arg)) => param == arg,
            (Self::ParamQueryMember(param), ExecutorSlot::Positional(arg)) => param == arg,
            (Self::ParamQueryMember(param), ExecutorSlot::OptionProperty(arg, prop)) => {
                param == arg && prop == "query"
            }
            (Self::ParamProp(param, prop), ExecutorSlot::OptionProperty(arg, name)) => {
                param == arg && prop == name
            }
            _ => false,
        }
    }

    pub fn matches_escape(&self, slot: &ExecutorSlot) -> bool {
        match (self, slot) {
            (
                Self::Param(param),
                ExecutorSlot::Positional(arg) | ExecutorSlot::OptionProperty(arg, _),
            ) => param == arg,
            _ => self.matches_direct(slot),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HelperCallee {
    LocalFn(u32),
    Name(String),
    Member(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryEffect {
    DirectSql {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
        line: u32,
        fallback_sql: Option<String>,
    },
    ForwardCall {
        origin: ExecutorOrigin,
        callee: HelperCallee,
        target_slot: ExecutorSlot,
        /// True when an options-object parameter was forwarded whole, so an
        /// incoming `OptionProperty(_, prop)` keeps `prop` at `target_arg`.
        passthrough_options: bool,
    },
    Unresolved {
        origin: ExecutorOrigin,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelper {
    pub effects: Vec<InventoryEffect>,
    pub rest_param: Option<usize>,
    pub rest_used: bool,
    pub alias: Option<HelperCallee>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelpers {
    pub top_level: FxHashMap<String, InventoryHelper>,
    pub scoped: FxHashMap<u32, InventoryHelper>,
    pub covered_spans: FxHashSet<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryHelperInvocation {
    pub callee: Option<HelperCallee>,
    pub slot: Option<ExecutorSlot>,
    pub relative_owners: Vec<u32>,
    pub call: EmbeddedSqlCall,
    pub span: (u32, u32),
}
