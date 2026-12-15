use super::{
    BindingPattern, Expression, FxHashSet, ImportCollector, LookupKey, RunnerTables, Statement,
    ValueExpression, VariableDeclarator,
};
use oxc_ast::ast::{ArrayExpressionElement, TSType, TSTypeName};

pub(super) fn const_literal<'a, 'b>(expression: &'a Expression<'b>) -> Option<&'a Expression<'b>> {
    let Expression::TSAsExpression(assertion) = expression.without_parentheses() else {
        return None;
    };
    let TSType::TSTypeReference(reference) = &assertion.type_annotation else {
        return None;
    };
    matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if name.name == "const")
        .then(|| assertion.expression.without_parentheses())
}

pub(super) fn runner_dispatch(body: &Statement<'_>, runner: &str) -> Option<(u32, usize)> {
    let statement = match body {
        Statement::BlockStatement(block) => {
            let [statement] = block.body.as_slice() else {
                return None;
            };
            statement
        }
        statement => statement,
    };
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let expression = match statement.expression.get_inner_expression() {
        Expression::AwaitExpression(value) => value.argument.get_inner_expression(),
        value => value,
    };
    let Expression::CallExpression(call) = expression else {
        return None;
    };
    if call.optional
        || !matches!(&call.callee, Expression::Identifier(callee) if callee.name != runner)
    {
        return None;
    }
    let mut position = None;
    for (index, argument) in call.arguments.iter().enumerate() {
        let value = argument.as_expression()?.get_inner_expression();
        match value {
            Expression::Identifier(name) if name.name == runner && position.is_none() => {
                position = Some(index);
            }
            Expression::StaticMemberExpression(member)
                if member.property.name == "name"
                    && matches!(&member.object, Expression::Identifier(name) if name.name == runner) =>
                {}
            value if super::super::collect::expression_is_literal(Some(value)) => {}
            _ => return None,
        }
    }
    Some((call.span.start, position?))
}

impl ImportCollector {
    pub(super) fn runner_array(&self, expression: &Expression<'_>) -> Option<Vec<ValueExpression>> {
        let Expression::ArrayExpression(array) = const_literal(expression).unwrap_or(expression)
        else {
            return None;
        };
        if array.elements.len() > 32 {
            return None;
        }
        array
            .elements
            .iter()
            .map(|element| match element {
                ArrayExpressionElement::Identifier(_)
                | ArrayExpressionElement::ArrowFunctionExpression(_)
                | ArrayExpressionElement::FunctionExpression(_) => {
                    Some(self.value_expression(element.as_expression()?))
                }
                _ => None,
            })
            .collect()
    }
}

fn fixed_runner_key(expression: &Expression<'_>) -> Option<String> {
    use oxc_syntax::number::ToJsString;
    match expression.get_inner_expression() {
        Expression::StringLiteral(key) => Some(crate::ast::js_literal(key).into_owned()),
        Expression::TemplateLiteral(key) if key.expressions.is_empty() => {
            let quasi = key.quasis.first()?;
            quasi.value.cooked?;
            Some(crate::ast::template_quasi_text(quasi).into_owned())
        }
        Expression::NumericLiteral(key) => Some(key.value.to_js_string()),
        Expression::UnaryExpression(unary)
            if unary.operator == oxc_ast::ast::UnaryOperator::UnaryNegation =>
        {
            let Expression::NumericLiteral(key) = unary.argument.get_inner_expression() else {
                return None;
            };
            Some((-key.value).to_js_string())
        }
        _ => None,
    }
}

impl ImportCollector {
    pub(super) fn runner_lookup_key(&self, expression: &Expression<'_>) -> Option<LookupKey> {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => Some(
                self.callee_binding_scope(name.name.as_str())
                    .map_or(LookupKey::Dynamic, |scope| {
                        LookupKey::Binding(scope, name.name.to_string())
                    }),
            ),
            literal => fixed_runner_key(literal).map(LookupKey::Fixed),
        }
    }

    pub(super) fn record_runner_constant(&mut self, declaration: &VariableDeclarator<'_>) {
        if let (BindingPattern::BindingIdentifier(name), Some(key)) = (
            &declaration.id,
            declaration.init.as_ref().and_then(fixed_runner_key),
        ) {
            let scope = self.current_lexical_scope_id();
            self.receiver_escapes
                .runner_tables
                .constant_keys
                .entry(scope)
                .or_default()
                .insert(name.name.to_string(), key);
        }
    }

    pub(in super::super) fn finish_runner_tables(&mut self) {
        let data = std::mem::take(&mut self.receiver_escapes.runner_tables);
        let exports = self.value_flow.for_of.exported.get(&0);
        let closed = |name: &str| {
            !data.escaped.contains(name) && !exports.is_some_and(|names| names.contains(name))
        };
        let closed_aliases: FxHashSet<_> = data
            .aliases
            .iter()
            .filter_map(|(alias, tables)| {
                (closed(alias) && tables.iter().all(|table| closed(table)))
                    .then_some(alias.as_str())
            })
            .collect();
        for lookup in &data.lookups {
            let Some(table) = data
                .tables
                .get(&lookup.table)
                .filter(|_| closed(&lookup.table))
            else {
                continue;
            };
            if table
                .aliases
                .iter()
                .all(|alias| closed_aliases.contains(alias.as_str()))
            {
                let members = match data.fixed_key(&lookup.key) {
                    Some(key) => {
                        let Some(range) = table.keys.get(key) else {
                            continue;
                        };
                        table.members[range.clone()].to_vec().into()
                    }
                    None => table.members.clone(),
                };
                self.value_flow
                    .for_of
                    .runner_dispatches
                    .insert(lookup.offset, (lookup.argument, members));
            }
        }
    }
}

impl RunnerTables {
    fn fixed_key<'a>(&'a self, key: &'a LookupKey) -> Option<&'a str> {
        match key {
            LookupKey::Fixed(key) => Some(key),
            LookupKey::Binding(scope, name) => {
                self.constant_keys.get(scope)?.get(name).map(String::as_str)
            }
            LookupKey::Dynamic => None,
        }
    }
}
