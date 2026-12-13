#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceiverDispatch {
    pub callbacks: FxHashMap<CallableId, IterationReceiver>,
    pub super_access: FxHashMap<usize, (bool, bool)>,
    pub getters: FxHashMap<CallableId, FxHashSet<String>>,
    pub setters: FxHashMap<CallableId, FxHashSet<String>>,
}

// A function callback takes its receiver from the second argument. An
// arrow instead keeps the lexical receiver, even when this argument exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IterationReceiver {
    pub binding: Option<(usize, String)>,
    pub instance: bool,
}

impl ImportCollector {
    fn has_array_receiver(&self, call: &CallExpression<'_>) -> bool {
        if call.arguments.len() < 2 {
            return false;
        }
        let Some(object) = iteration_object(call) else {
            return false;
        };
        match crate::syntax_helpers::unwrap_ts_wrappers(object) {
            Expression::ArrayExpression(_) => true,
            Expression::Identifier(id) => self.known_array(id.name.as_str()),
            _ => false,
        }
    }

    fn push_member_reference(&mut self, name: String, span: oxc_span::Span, read: bool) {
        let is_super = name.starts_with("super.");
        let index = self.symbol_references.len();
        self.push_value_symbol_reference(name);
        if is_super && index < self.symbol_references.len() {
            let write = self
                .assignment_member
                .is_some_and(|assignment| assignment.span == span);
            self.receiver_dispatch
                .super_access
                .insert(index, (read, write));
        }
    }
}

// Iteration recognition already requires a statically named method. Preserve
// TypeScript assertions on the object for the fixed-tuple proof.
fn iteration_object<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    let object = match crate::syntax_helpers::unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member) => &member.object,
        Expression::ComputedMemberExpression(member) => &member.object,
        _ => return None,
    };
    // Only tuple proofs gain grouping support. Enumeration calls keep
    // their original syntax so grouping cannot broaden record exemptions.
    let inner = object.without_parentheses();
    Some(
        if matches!(inner, Expression::Identifier(_)) || literal_fixed_tuple(inner) {
            inner
        } else {
            object
        },
    )
}
