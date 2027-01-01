#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecursionFacts {
    /// Imported callable values needing the graph's binding and barrel resolution.
    pub imported_values: Vec<FunctionCall>,
    pub failed_imports: Option<std::sync::Arc<[(String, String)]>>,
    pub counters: FxHashMap<u32, RecursionCounter>,
    pub numbers: FxHashMap<(u32, usize), i64>,
    pub arities: FxHashMap<u32, usize>,
    pub call_facts: FxHashMap<u32, RecursiveCallFacts>,
    /// Maps candidate call offsets to potential awaited page reads.
    pub recursive_capped_cursor_calls: FxHashMap<u32, u32>,
    /// Early-returning `if (cond) { return; }` body spans per enclosing callable.
    pub early_return_spans: FxHashMap<CallableId, Vec<(u32, u32)>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecursiveCallFacts {
    /// Enclosing function whose parameters may guard this call (including when
    /// the call is inside an inline callback such as `withTx(tx => fn(id, tx))`).
    pub enclosing_owner: Option<CallableId>,
    /// Span `(start, end)` covering the owner's parameters and body.
    pub owner_span: Option<(u32, u32)>,
    pub retry: Retry,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Retry {
    #[default]
    Unguarded,
    Enabled,
    Disabled,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiteralVal {
    Bool(bool),
    /// Stored via `f64::to_bits` so the struct can derive `Eq`.
    Num(u64),
    Str(String),
    Null,
}

impl LiteralVal {
    pub fn num(value: f64) -> Self {
        let normalized = if value == 0.0 { 0.0 } else { value };
        Self::Num(normalized.to_bits())
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Num(bits) => {
                let n = f64::from_bits(*bits);
                n != 0.0 && !n.is_nan()
            }
            Self::Str(s) => !s.is_empty(),
            Self::Null => false,
        }
    }
}

impl ImportCollector {
    fn record_imported_recursion_value(&mut self, expr: &Expression<'_>) {
        if !matches!(
            expr,
            Expression::Identifier(_)
                | Expression::StaticMemberExpression(_)
                | Expression::ComputedMemberExpression(_)
        ) || self.recursion_callee == Some(expr.span())
        {
            return;
        }
        let Some(name) = simple_callee_name(expr) else {
            return;
        };
        if self.call_target_identity(&name) != CallTargetIdentity::ModuleExport {
            return;
        }
        self.recursion_values.push(FunctionCall {
            caller: self.current_function(),
            caller_id: self.current_function_id(),
            syntactic_caller: None,
            callee_binding_scope: self.callee_binding_scope(&name),
            callee: name,
            offset: expr.span().start,
            line: 0,
            is_callback: false,
            invocation: InvocationKind::Call,
            target_identity: CallTargetIdentity::ModuleExport,
            static_arg: None,
        });
    }
}
