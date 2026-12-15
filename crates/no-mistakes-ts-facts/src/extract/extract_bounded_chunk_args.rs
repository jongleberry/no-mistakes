struct ChunkCalls<'c, 'a> {
    collector: &'c ImportCollector,
    written_roots: FxHashSet<&'c str>,
    counter: &'a str,
    array: &'a str,
    step: ChunkStep<'a>,
    body_start: u32,
    values: FxHashMap<&'a str, ChunkBinding>,
    mutable_items: FxHashMap<&'a str, MutableChunkBinding>,
    carried_items: FxHashMap<&'a str, u32>,
    carry_edges: FxHashMap<&'a str, Vec<(&'a str, u32)>>,
    shared_item_write: bool,
    item_objects: FxHashSet<u32>,
    invalidated: ChunkInvalidations,
    offsets: Vec<u32>,
}

#[derive(Clone, Copy)]
struct MutableChunkBinding {
    declaration: u32,
    function_scoped: bool,
    aliases_enclosing: bool,
    object_origin: Option<u32>,
}

// Higher values take precedence when a call receives multiple arguments.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ChunkValue {
    Independent,
    Batch,
    ContainsBatch,
    PerItem,
}

#[derive(Clone)]
struct ChunkBinding {
    origin: u32,
    declaration: u32,
    aliases: FxHashSet<u32>,
    contained: FxHashSet<u32>,
    value: ChunkValue,
    scalar_elements: bool,
    counter_snapshot: bool,
}

impl ChunkBinding {
    fn per_item(declaration: u32) -> Self {
        Self {
            origin: declaration,
            declaration,
            aliases: FxHashSet::default(),
            contained: FxHashSet::default(),
            value: ChunkValue::PerItem,
            scalar_elements: false,
            counter_snapshot: false,
        }
    }

    fn direct_origins(&self) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(self.origin).chain(self.aliases.iter().copied())
    }

    fn retained_origins(&self, spread: bool) -> impl Iterator<Item = u32> + '_ {
        // A shallow copy carries nested references, but cannot escape its source array.
        let retain_origin = !spread || self.value == ChunkValue::PerItem;
        std::iter::once(self.origin).filter(move |_| retain_origin)
            .chain(self.aliases.iter().copied().filter(move |_| !spread))
            .chain(self.contained.iter().copied())
    }
}

impl ChunkCalls<'_, '_> {
    fn is_slice(&self, call: &CallExpression<'_>, member: &StaticMemberExpression<'_>) -> bool {
        let [start, end] = call.arguments.as_slice() else {
            return false;
        };
        member.property.name == "slice"
            && matches!(&member.object, Expression::Identifier(id) if id.name == self.array)
            && matches!(start.as_expression(), Some(Expression::Identifier(id)) if id.name == self.counter)
            && matches!(end.as_expression().map(Expression::get_inner_expression), Some(Expression::BinaryExpression(end))
                if end.operator == BinaryOperator::Addition
                    && matches!(&end.left, Expression::Identifier(id) if id.name == self.counter)
                    && self.collector.same_chunk_end(&end.right, self.step))
    }

    fn argument(&self, expression: &Expression<'_>) -> ChunkValue {
        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        match expression {
            Expression::Identifier(id) => {
                if self.is_item_object(id.name.as_str()) {
                    return ChunkValue::PerItem;
                }
                if let Some(binding) = self.values.get(id.name.as_str()) {
                    return if binding.retained_origins(false).any(|origin| self.invalidated.origins.contains(&origin))
                    {
                        ChunkValue::PerItem
                    } else {
                        binding.value
                    };
                }
            }
            Expression::CallExpression(call) if !call.optional => {
                if let Expression::StaticMemberExpression(member) = &call.callee {
                    if !member.optional && self.is_slice(call, member) {
                        return ChunkValue::Batch;
                    }
                    if let Some(value) = self.read_only_map_result(call) {
                        return value;
                    }
                }
            }
            Expression::ArrayExpression(array) => {
                return self.array_argument(array);
            }
            Expression::TaggedTemplateExpression(tagged) => {
                return tagged.quasi.expressions.iter().map(|argument| match self.argument(argument) {
                    ChunkValue::Batch => ChunkValue::ContainsBatch,
                    value => value,
                }).max().unwrap_or(ChunkValue::Independent);
            }
            Expression::StaticMemberExpression(member)
                if self.alias_binding(&member.object).is_some()
                    && self.argument(&member.object) == ChunkValue::Independent =>
            {
                return ChunkValue::Independent;
            }
            Expression::StaticMemberExpression(member)
                if member.property.name == "length"
                    && self.argument(&member.object) == ChunkValue::Batch =>
            {
                return ChunkValue::Independent;
            }
            _ => {}
        }
        let references = cursor_plain_references(expression, true);
        if references.contains(self.counter)
            || references.iter().any(|name| {
                self.values.contains_key(name.as_str()) || self.is_item_object(name)
            })
        {
            ChunkValue::PerItem
        } else {
            ChunkValue::Independent
        }
    }

    fn array_argument(&self, array: &oxc_ast::ast::ArrayExpression<'_>) -> ChunkValue {
        use oxc_ast::ast::ArrayExpressionElement;
        array.elements.iter().map(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => self.spread(&spread.argument),
            _ => match element.as_expression().map(|expr| self.argument(expr)) {
                Some(ChunkValue::Batch) => ChunkValue::ContainsBatch,
                Some(value) => value,
                None => ChunkValue::PerItem,
            },
        }).max().unwrap_or(ChunkValue::Independent)
    }

    fn spread(&self, expression: &Expression<'_>) -> ChunkValue {
        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        match self.argument(expression) {
            value @ (ChunkValue::Batch | ChunkValue::ContainsBatch) => value,
            ChunkValue::Independent if matches!(expression, Expression::ArrayExpression(_)) => {
                ChunkValue::Independent
            }
            _ => ChunkValue::PerItem,
        }
    }

    fn is_batch_slice_copy(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return false;
        };
        !call.optional && !member.optional && member.property.name == "slice"
            && self.argument(&member.object) == ChunkValue::Batch
    }
}
