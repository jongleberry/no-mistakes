mod resolution;
pub use resolution::EffectResolution;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorSlot {
    Positional(usize),
    OptionProperty(usize, String),
    /// The property holds an options object, `{ queryOptions: { query: tx } }`.
    OptionHolder(usize, String),
}

impl ExecutorSlot {
    pub fn arg_index(&self) -> usize {
        match self {
            Self::Positional(arg) | Self::OptionProperty(arg, _) | Self::OptionHolder(arg, _) => {
                *arg
            }
        }
    }

    fn property(&self) -> Option<&String> {
        match self {
            Self::Positional(_) => None,
            Self::OptionProperty(_, property) | Self::OptionHolder(_, property) => Some(property),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutorOrigin {
    Param(usize),
    ParamProp(usize, String),
    /// `x.prop` beside SQL at a library call. With a positional argument `x` is
    /// the transaction and `prop` its own; in options it is the option `prop`.
    ParamMember(usize, String),
    /// Name bound from parameter `usize` through an unmodeled pattern (nested
    /// destructuring, array pattern, rest, or computed key).
    ParamUnmodeled(usize, Option<String>),
    Rest(usize, Vec<String>),
}

impl ExecutorOrigin {
    pub fn param_index(&self) -> usize {
        match self {
            Self::Param(p)
            | Self::ParamProp(p, _)
            | Self::ParamMember(p, _)
            | Self::ParamUnmodeled(p, _)
            | Self::Rest(p, _) => *p,
        }
    }

    pub fn member(&self, prop: &str, callable_only: bool) -> Option<(Self, bool)> {
        match self {
            Self::Rest(_, keys) if keys.iter().any(|k| k == prop) => None,
            Self::Param(idx) | Self::Rest(idx, _) if !callable_only => {
                Some((Self::ParamProp(*idx, prop.to_owned()), prop == "query"))
            }
            Self::ParamProp(_, p) if prop == "query" && (!callable_only || p == "query") => {
                Some((self.clone(), true))
            }
            Self::ParamUnmodeled(..) => Some((self.clone(), false)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperCallee {
    LocalFn(u32),
    Imported(String, String),
    Name(String),
    Member(String, String),
    CollectionMethod(String, String),
    /// No helper: SQL at this place of the calling file itself.
    Statement((u32, u32)),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryEffect {
    DirectSql {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
    },
    ForwardCall {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
        /// Where a gap is reported when that is not the call.
        gap: Option<(u32, u32)>,
        callee: Option<HelperCallee>,
        target_slot: ExecutorSlot,
        /// True when the value itself was forwarded and not its `.query`, so an
        /// options object keeps its properties at `target_slot`.
        passthrough_options: bool,
    },
    Unresolved {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
    },
    /// A read of a property of `origin`, `input.queryOptions.notify`.
    MemberRead {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
    },
    /// The executor can be used where the helper's summary cannot follow it.
    /// `postgres-lock-inventory` does not report these.
    UnreadUse {
        origin: ExecutorOrigin,
        call_span: (u32, u32),
        /// True when the executor itself is handed back, not called.
        value: bool,
        /// When not empty, the use counts only if one of these imported names
        /// can be SQL.
        imports: Vec<super::NameRef>,
    },
}
