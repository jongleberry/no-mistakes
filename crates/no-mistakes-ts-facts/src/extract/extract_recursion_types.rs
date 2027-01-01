#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecursionFacts {
    pub call_facts: FxHashMap<u32, RecursiveCallFacts>,
    /// Maps a recursive call offset to its proven awaiting page-read call offset.
    pub recursive_capped_cursor_calls: FxHashMap<u32, u32>,
    /// Early-returning `if (cond) { return/throw; }` body spans per enclosing callable.
    pub early_return_spans: FxHashMap<CallableId, Vec<(u32, u32)>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecursiveCallFacts {
    /// Enclosing function whose parameters may guard this call (including when
    /// the call is inside an inline callback such as `withTx(tx => fn(id, tx))`).
    pub enclosing_owner: Option<CallableId>,
    /// Span `(start, end)` of `enclosing_owner`'s body.
    pub owner_span: Option<(u32, u32)>,
    /// Guards on `enclosing_owner`'s parameters that must hold to reach this call.
    pub guards: Vec<ParamGuard>,
    pub has_spread_arg: bool,
    /// Proof for each positional argument of the call (populated when `guards` is non-empty).
    pub arg_proofs: Vec<RecursiveArgProof>,
    /// Present when this call sits inside an exclusive early-return or if/else branch.
    pub exclusive_branch: Option<ExclusiveBranch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExclusiveBranch {
    EarlyReturn {
        branch_start: u32,
        branch_end: u32,
    },
    IfElse {
        own_start: u32,
        own_end: u32,
        other_start: u32,
        other_end: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamGuard {
    pub param_index: usize,
    pub prop: Option<String>,
    pub kind: ParamGuardKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamGuardKind {
    Falsy,
    Truthy,
    Nullish,
    NonNullish,
    EqLiteral(LiteralVal),
    NeqLiteral(LiteralVal),
    Lt(u64),
    Lte(u64),
    Gt(u64),
    Gte(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiteralVal {
    Bool(bool),
    /// Stored via `f64::to_bits` so the struct can derive `Eq`.
    Num(u64),
    Str(String),
    Null,
    Undefined,
}

impl LiteralVal {
    pub fn num(value: f64) -> Self {
        let normalized = if value == 0.0 { 0.0 } else { value };
        Self::Num(normalized.to_bits())
    }

    pub fn as_num(&self) -> Option<f64> {
        match self {
            Self::Num(bits) => Some(f64::from_bits(*bits)),
            _ => None,
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Num(bits) => {
                let n = f64::from_bits(*bits);
                n != 0.0 && !n.is_nan()
            }
            Self::Str(s) => !s.is_empty(),
            Self::Null | Self::Undefined => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecursiveArgProof {
    TruthyNonNullish,
    Literal(LiteralVal),
    ObjectWithProp(Vec<(String, RecursiveArgProof)>),
    Opaque,
}

impl ParamGuardKind {
    pub fn is_falsified_by(&self, proof: &RecursiveArgProof) -> bool {
        match (self, proof) {
            (
                Self::Falsy | Self::Nullish,
                RecursiveArgProof::TruthyNonNullish | RecursiveArgProof::ObjectWithProp(_),
            ) => true,
            (Self::Falsy, RecursiveArgProof::Literal(lit)) => lit.is_truthy(),
            (Self::Nullish, RecursiveArgProof::Literal(lit)) => {
                !matches!(lit, LiteralVal::Null | LiteralVal::Undefined)
            }
            (Self::Truthy, RecursiveArgProof::Literal(lit)) => !lit.is_truthy(),
            (Self::NonNullish, RecursiveArgProof::Literal(lit)) => {
                matches!(lit, LiteralVal::Null | LiteralVal::Undefined)
            }
            (Self::EqLiteral(expected), RecursiveArgProof::Literal(actual)) => expected != actual,
            (
                Self::EqLiteral(LiteralVal::Null | LiteralVal::Undefined | LiteralVal::Bool(false)),
                RecursiveArgProof::TruthyNonNullish | RecursiveArgProof::ObjectWithProp(_),
            ) => true,
            (Self::NeqLiteral(forbidden), RecursiveArgProof::Literal(actual)) => forbidden == actual,
            (Self::Lt(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n >= f64::from_bits(*bits))
            }
            (Self::Lte(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n > f64::from_bits(*bits))
            }
            (Self::Gt(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n <= f64::from_bits(*bits))
            }
            (Self::Gte(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n < f64::from_bits(*bits))
            }
            _ => false,
        }
    }

    pub fn is_satisfied_by(&self, proof: &RecursiveArgProof) -> bool {
        match (self, proof) {
            (
                Self::Truthy | Self::NonNullish,
                RecursiveArgProof::TruthyNonNullish | RecursiveArgProof::ObjectWithProp(_),
            ) => true,
            (Self::Truthy, RecursiveArgProof::Literal(lit)) => lit.is_truthy(),
            (Self::NonNullish, RecursiveArgProof::Literal(lit)) => {
                !matches!(lit, LiteralVal::Null | LiteralVal::Undefined)
            }
            (Self::Falsy, RecursiveArgProof::Literal(lit)) => !lit.is_truthy(),
            (Self::Nullish, RecursiveArgProof::Literal(lit)) => {
                matches!(lit, LiteralVal::Null | LiteralVal::Undefined)
            }
            (Self::EqLiteral(expected), RecursiveArgProof::Literal(actual)) => expected == actual,
            (Self::NeqLiteral(forbidden), RecursiveArgProof::Literal(actual)) => forbidden != actual,
            (
                Self::NeqLiteral(LiteralVal::Null | LiteralVal::Undefined),
                RecursiveArgProof::TruthyNonNullish | RecursiveArgProof::ObjectWithProp(_),
            ) => true,
            (Self::Lt(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n < f64::from_bits(*bits))
            }
            (Self::Lte(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n <= f64::from_bits(*bits))
            }
            (Self::Gt(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n > f64::from_bits(*bits))
            }
            (Self::Gte(bits), RecursiveArgProof::Literal(actual)) => {
                actual.as_num().is_some_and(|n| n >= f64::from_bits(*bits))
            }
            _ => false,
        }
    }

    pub fn is_once_only_shaped(&self) -> bool {
        matches!(
            self,
            Self::Falsy | Self::Truthy | Self::Nullish | Self::NonNullish | Self::EqLiteral(_)
        )
    }
}

impl RecursiveArgProof {
    pub fn prop(&self, name: &str) -> &RecursiveArgProof {
        match self {
            Self::ObjectWithProp(props) => props
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v)
                .unwrap_or(&Self::Opaque),
            _ => &Self::Opaque,
        }
    }
}
