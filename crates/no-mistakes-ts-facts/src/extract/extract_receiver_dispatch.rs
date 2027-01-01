#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceiverDispatch {
    pub callbacks: FxHashMap<CallableId, IterationReceiver>,
    pub super_access: FxHashMap<usize, (bool, bool)>,
    /// Sorted indices of `symbol_references` that are no use of their own: `ns`
    /// in `ns.member`, `extends ns.Member`, `</ns.Member>` and `export { ns }`,
    /// but not in `const { member } = ns`.
    pub objects: Vec<usize>,
    pub getters: FxHashMap<CallableId, FxHashSet<String>>,
    pub setters: FxHashMap<CallableId, FxHashSet<String>>,
    pub heritage_bases: Vec<ClassHeritageBase>,
    /// Synthetic owners evaluated at module load, excluding plain aliases.
    pub eager_initializers: FxHashSet<CallableId>,
    pub returned_classes: FxHashMap<CallableId, Vec<CallableId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassHeritageBase {
    pub class_id: CallableId,
    pub scope: String,
    pub expression: ValueExpression,
}

// A function callback takes its receiver from the second argument. An
// arrow instead keeps the lexical receiver, even when this argument exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IterationReceiver {
    pub binding: Option<(usize, String)>,
    pub instance: bool,
}

impl ImportCollector {
    fn note_eager_initializer(&mut self, start: u32, value: Option<&Expression<'_>>) {
        // Plain forwarding is already covered by the export walk.
        if matches!(value.map(Expression::get_inner_expression), Some(Expression::Identifier(_))) {
            return;
        }
        if self.collect_symbol_references && self.function_stack.is_empty() {
            self.receiver_dispatch.eager_initializers.insert(CallableId(start));
        }
    }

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

    fn push_member_reference(
        &mut self,
        name: String,
        span: oxc_span::Span,
        object: &Expression<'_>,
        read: bool,
    ) {
        let is_super = name.starts_with("super.");
        let index = self.symbol_references.len();
        self.push_value_symbol_reference(name, span.start);
        self.note_object_reference(index, span);
        // The walk visits the object next.
        self.reference_object = Some(crate::syntax_helpers::unwrap_ts_wrappers(object).span());
        if is_super && index < self.symbol_references.len() {
            let write = self
                .assignment_member
                .is_some_and(|assignment| assignment.span == span);
            self.receiver_dispatch
                .super_access
                .insert(index, (read, write));
        }
    }

    /// Records a dotted name whose `head` the walk visits next.
    fn push_qualified_reference(
        &mut self,
        name: String,
        span: oxc_span::Span,
        head: oxc_span::Span,
    ) {
        let index = self.symbol_references.len();
        self.push_value_symbol_reference(name, span.start);
        self.note_object_reference(index, span);
        self.note_erased_reference(index);
        self.reference_object = Some(head);
    }

    /// Marks the reference at `index` as a type name, inside `walk_as_type_names`.
    fn note_erased_reference(&mut self, index: usize) {
        if self.namespace.type_depth > 0 && index < self.symbol_references.len() {
            self.erased_references.push(index);
        }
    }

    /// Marks the reference at `index`, when `span` is the name that was announced
    /// as no use of its own.
    fn note_object_reference(&mut self, index: usize, span: oxc_span::Span) {
        if self.reference_object == Some(span) && index < self.symbol_references.len() {
            self.receiver_dispatch.objects.push(index);
        }
    }

    fn note_returned_class_expressions(
        &mut self,
        owner: CallableId,
        expression: &Expression<'_>,
    ) {
        let mut classes = Vec::new();
        collect_returned_class_expressions(expression, &mut classes);
        if !classes.is_empty() {
            self.receiver_dispatch
                .returned_classes
                .entry(owner)
                .or_default()
                .extend(classes);
        }
    }
}

fn collect_returned_class_expressions(expression: &Expression<'_>, out: &mut Vec<CallableId>) {
    match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::ClassExpression(class)
            if class.id.is_some() || class.heritage_expression().is_some() =>
        {
            out.push(CallableId(class.span.start));
        }
        Expression::ConditionalExpression(conditional) => {
            collect_returned_class_expressions(&conditional.consequent, out);
            collect_returned_class_expressions(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            collect_returned_class_expressions(&logical.left, out);
            collect_returned_class_expressions(&logical.right, out);
        }
        _ => {}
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
