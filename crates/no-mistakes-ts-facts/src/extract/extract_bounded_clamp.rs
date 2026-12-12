#[derive(Clone, Copy)]
struct ChunkStep<'a> {
    value: f64,
    exact: bool,
    expr: &'a Expression<'a>,
}

impl ImportCollector {
    fn builtin_bounded_math(&self) -> bool {
        !self.bounded_domains.imported_math
            && !self.bounded_domains.math_written
            && self.callee_binding_scope("Math").is_none()
    }

    fn clamp_cap(&self, expression: &Expression<'_>, call_operand: bool) -> Option<f64> {
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::Identifier(id) => match self.bounded_value(id.name.as_str())? {
                BoundedValue::Clamped(cap) => Some(cap),
                _ => None,
            },
            Expression::CallExpression(call) => self.clamp_call(call, call_operand).map(|(cap, _)| cap),
            _ => None,
        }
    }

    fn clamp_call(&self, call: &CallExpression<'_>, call_operand: bool) -> Option<(f64, Vec<String>)> {
        if !self.builtin_bounded_math()
            || !matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(&call.callee),
                Expression::StaticMemberExpression(_)
            )
            || simple_callee_name(&call.callee).as_deref() != Some("Math.min")
            || call.arguments.len() < 2
        {
            return None;
        }
        let mut cap: Option<f64> = None;
        let mut operands = Vec::new();
        for argument in &call.arguments {
            let expression = argument.as_expression()?;
            if let Some(number) = self.bounded_number(expression) {
                cap = Some(cap.map_or(number, |current| current.min(number)));
                operands.push(
                    stable_operand_name(expression).unwrap_or_else(|| number.to_string()),
                );
            } else if !call_operand
                || !matches!(crate::syntax_helpers::unwrap_ts_wrappers(expression), Expression::CallExpression(_))
            {
                operands.push(stable_operand_name(expression)?);
            }
        }
        cap.filter(|cap| *cap > 1.0).map(|cap| (cap, operands))
    }

    fn chunk_step_value(&self, expression: &Expression<'_>) -> Option<f64> {
        self.bounded_number(expression)
            .or_else(|| self.clamp_cap(expression, false))
    }

    fn chunk_step_names(&self, step: ChunkStep<'_>) -> Vec<String> {
        match crate::syntax_helpers::unwrap_ts_wrappers(step.expr) {
            Expression::Identifier(id) => vec![id.name.to_string()],
            Expression::CallExpression(call) => self
                .clamp_call(call, false)
                .map(|(_, operands)| ["Math".to_string()].into_iter().chain(operands).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn chunk_step_roots(&self, step: ChunkStep<'_>) -> Vec<String> {
        self.chunk_step_names(step)
            .into_iter()
            .filter(|name| name.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$'))
            .map(|name| name.split('.').next().unwrap_or_default().to_string())
            .collect()
    }

    fn chunk_step_member_roots(&self, step: ChunkStep<'_>) -> Vec<String> {
        self.chunk_step_names(step)
            .into_iter()
            .flat_map(|name| {
                // Any parent of a nested limit can be passed to a mutating helper.
                let mut roots = Vec::new();
                for (end, _) in name.match_indices('.') {
                    let parent = &name[..end];
                    roots.push(parent.to_owned());
                    // Dynamic keys and shallow copies can expose any nested object.
                    if let Some((base, _)) = parent.rsplit_once('.') {
                        roots.push(format!("{base}.*"));
                    }
                }
                roots
            })
            .collect()
    }

    fn same_chunk_end(&self, end: &Expression<'_>, step: ChunkStep<'_>) -> bool {
        let end = crate::syntax_helpers::unwrap_ts_wrappers(end);
        match (end, crate::syntax_helpers::unwrap_ts_wrappers(step.expr)) {
            (Expression::NumericLiteral(_), _) => {
                step.exact && self.bounded_number(end) == Some(step.value)
            }
            (Expression::Identifier(end_id), Expression::Identifier(name)) => {
                end_id.name == name.name && self.chunk_step_value(end) == Some(step.value)
            }
            (Expression::CallExpression(end), Expression::CallExpression(update)) => {
                let end = self.clamp_call(end, false);
                end.is_some() && end == self.clamp_call(update, false)
            }
            _ => false,
        }
    }
}

fn stable_operand_name(expression: &Expression<'_>) -> Option<String> {
    matches!(
        crate::syntax_helpers::unwrap_ts_wrappers(expression),
        Expression::Identifier(_) | Expression::StaticMemberExpression(_)
    )
    .then(|| simple_callee_name(expression))
    .flatten()
    .filter(|name| !name.contains("<unknown>"))
}

// Record the selected object, not its parents. Reading options.batch.limit
// exposes a number, whereas passing options.batch can change that number.
fn chunk_member_paths(object: &Expression<'_>, suffix: &str, names: &mut FxHashSet<String>) -> bool {
    let object = object.get_inner_expression();
    if let Some((left, right)) = chunk_alternatives(object) {
        let a = chunk_member_paths(left, suffix, names);
        let b = chunk_member_paths(right, suffix, names);
        return a && b;
    }
    match object {
        Expression::Identifier(id) => {
            names.insert(format!("{}.{suffix}", id.name));
            true
        }
        Expression::StaticMemberExpression(member) => {
            let suffix = format!("{}.{suffix}", member.property.name);
            chunk_member_paths(&member.object, &suffix, names)
        }
        Expression::ComputedMemberExpression(member) => computed_chunk_key(member).is_some_and(|key| {
            chunk_member_paths(&member.object, &format!("{key}.{suffix}"), names)
        }),
        _ => false,
    }
}

fn computed_chunk_key<'a>(member: &ComputedMemberExpression<'a>) -> Option<&'a str> {
    member.static_property_name()?.as_str()
}

fn direct_spread(spread: &oxc_ast::ast::SpreadElement<'_>) -> bool {
    matches!(
        spread.argument.get_inner_expression(),
        Expression::Identifier(_)
    )
}

fn restore_outer_escapes(
    escapes: &mut FxHashSet<String>,
    params: &oxc_ast::ast::FormalParameters<'_>,
    outer: FxHashSet<String>,
) {
    for binding in params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
    {
        escapes.retain(|path| path.split('.').next() != Some(binding.name.as_str()));
    }
    escapes.extend(outer);
}
