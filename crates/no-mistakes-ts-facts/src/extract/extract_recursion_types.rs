#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecursionFacts {
    pub call_facts: FxHashMap<u32, RecursiveCallFacts>,
    /// Maps candidate call offsets to potential awaited page reads.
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
    Unknown,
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
    PlainObject(Vec<(String, RecursiveArgProof)>),
    ObjectWithProp(Vec<(String, RecursiveArgProof)>),
    Opaque,
}

impl ParamGuardKind {
    /// Evaluates this guard against `proof`: `Some(true)` means the guard surely
    /// holds, `Some(false)` means it surely does not, and `None` means unknown.
    pub fn evaluate(&self, proof: &RecursiveArgProof) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Truthy | Self::Falsy => {
                let truthy = match proof {
                    RecursiveArgProof::TruthyNonNullish
                    | RecursiveArgProof::PlainObject(_)
                    | RecursiveArgProof::ObjectWithProp(_) => true,
                    RecursiveArgProof::Literal(lit) => lit.is_truthy(),
                    RecursiveArgProof::Opaque => return None,
                };
                Some(truthy == matches!(self, Self::Truthy))
            }
            Self::Nullish | Self::NonNullish => {
                let nullish = match proof {
                    RecursiveArgProof::TruthyNonNullish
                    | RecursiveArgProof::PlainObject(_)
                    | RecursiveArgProof::ObjectWithProp(_) => false,
                    RecursiveArgProof::Literal(lit) => {
                        matches!(lit, LiteralVal::Null | LiteralVal::Undefined)
                    }
                    RecursiveArgProof::Opaque => return None,
                };
                Some(nullish == matches!(self, Self::Nullish))
            }
            Self::EqLiteral(expected) | Self::NeqLiteral(expected) => {
                let equal = match proof {
                    RecursiveArgProof::Literal(actual) => match (expected, actual) {
                        (LiteralVal::Num(a), LiteralVal::Num(b)) => {
                            f64::from_bits(*a) == f64::from_bits(*b)
                        }
                        _ => expected == actual,
                    },
                    RecursiveArgProof::PlainObject(_) | RecursiveArgProof::ObjectWithProp(_) => {
                        false
                    }
                    RecursiveArgProof::TruthyNonNullish if !expected.is_truthy() => false,
                    _ => return None,
                };
                Some(equal == matches!(self, Self::EqLiteral(_)))
            }
            Self::Lt(bits) | Self::Lte(bits) | Self::Gt(bits) | Self::Gte(bits) => {
                let RecursiveArgProof::Literal(actual) = proof else {
                    return None;
                };
                let n = actual.as_num()?;
                let bound = f64::from_bits(*bits);
                Some(match self {
                    Self::Lt(_) => n < bound,
                    Self::Lte(_) => n <= bound,
                    Self::Gt(_) => n > bound,
                    _ => n >= bound,
                })
            }
        }
    }

    pub fn is_falsified_by(&self, proof: &RecursiveArgProof) -> bool {
        self.evaluate(proof) == Some(false)
    }

    pub fn is_satisfied_by(&self, proof: &RecursiveArgProof) -> bool {
        self.evaluate(proof) == Some(true)
    }
}

impl RecursiveArgProof {
    pub fn prop(&self, name: &str) -> &RecursiveArgProof {
        match self {
            Self::ObjectWithProp(props) | Self::PlainObject(props) => props
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v)
                .unwrap_or(if matches!(self, Self::PlainObject(_)) {
                    &Self::Literal(LiteralVal::Undefined)
                } else {
                    &Self::Opaque
                }),
            _ => &Self::Opaque,
        }
    }
}
