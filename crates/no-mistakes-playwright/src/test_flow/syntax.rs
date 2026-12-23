use super::{Statement as Event, Trial, Value};
use crate::schema::ImportRef;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind, PropertyKey, Statement, UnaryOperator,
};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::GetSpan;

mod control_flow;
mod record;
mod registrar;
pub(super) use registrar::fixture;

pub(super) struct Syntax<'a, 'ast> {
    pub packages: Option<&'a std::collections::BTreeSet<String>>,
    pub semantic: &'a Semantic<'ast>,
    pub imports: FxHashMap<SymbolId, ImportRef>,
    pub newlines: Vec<usize>,
}

impl Syntax<'_, '_> {
    pub fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        let scope = self.semantic.scoping();
        let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
        (!scope.symbol_is_mutated(symbol)).then_some(symbol)
    }

    pub fn line(&self, offset: u32) -> u32 {
        1 + self
            .newlines
            .partition_point(|&newline| newline < offset as usize) as u32
    }
    pub fn statements(&self, statements: &[Statement<'_>]) -> Option<Vec<Event>> {
        let mut output = Vec::new();
        for statement in statements {
            match statement {
                Statement::ExpressionStatement(expression) => {
                    let value = self.value(&expression.expression)?;
                    output.push(Event::Call(self.line(expression.span.start), value));
                }
                Statement::VariableDeclaration(declaration) => {
                    for item in &declaration.declarations {
                        let BindingPattern::BindingIdentifier(id) = &item.id else {
                            return None;
                        };
                        let id = id.symbol_id.get()?;
                        if !declaration.kind.is_const()
                            || self.semantic.scoping().symbol_is_mutated(id)
                        {
                            return None;
                        }
                        output.push(Event::Bind(
                            id,
                            self.line(item.span.start),
                            self.value(item.init.as_ref()?)?,
                        ));
                    }
                }
                Statement::ReturnStatement(statement) => {
                    let Some(expression) = &statement.argument else {
                        output.push(Event::ReturnVoid);
                        break;
                    };
                    output.push(Event::Return(
                        self.line(expression.span().start),
                        self.expression(expression.get_inner_expression(), true)?,
                    ));
                    break;
                }
                _ => output.push(self.control_flow_statement(statement)?),
            }
        }
        Some(output)
    }

    pub fn concise_body(&self, expression: &Expression<'_>) -> Option<Vec<Event>> {
        Some(vec![Event::Return(
            self.line(expression.span().start),
            self.expression(expression.get_inner_expression(), true)?,
        )])
    }
    pub fn value(&self, expression: &Expression<'_>) -> Option<Value> {
        self.expression(expression.get_inner_expression(), false)
    }
    fn expression(&self, expression: &Expression<'_>, awaited: bool) -> Option<Value> {
        Some(match expression {
            Expression::Identifier(id) => self.symbol(id).map_or(Value::Other, |symbol| {
                self.imports
                    .get(&symbol)
                    .map_or(Value::Binding(symbol), |import| {
                        Value::Import(import.clone())
                    })
            }),
            Expression::ThisExpression(_) => Value::This,
            Expression::StaticMemberExpression(member) if !member.optional => Value::Member(
                Box::new(self.value(&member.object)?),
                member.property.name.to_string(),
            ),
            Expression::AwaitExpression(await_expr) => {
                return self.expression(await_expr.argument.get_inner_expression(), true);
            }
            Expression::CallExpression(call) if !call.optional => Value::Call(
                Box::new(self.value(&call.callee)?),
                self.arguments(&call.arguments)?,
                awaited,
            ),
            Expression::NewExpression(call) => {
                let import = match self.value(&call.callee)? {
                    Value::Import(import) => Some(import),
                    _ => None,
                };
                Value::New(import, self.arguments(&call.arguments)?)
            }
            Expression::ObjectExpression(object) => {
                let mut facts = super::containers::collect(self, expression, self.trial(object));
                facts.record = self.record(object);
                Value::Container(facts)
            }
            Expression::ArrayExpression(_) => {
                Value::Container(super::containers::collect(self, expression, Trial::Absent))
            }
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                Value::Text(template.quasis.first()?.value.cooked?.as_str()?.into())
            }
            Expression::TemplateLiteral(template) => Value::Template(
                super::containers::collect(self, expression, Trial::Absent).operations,
                self.template_parts(template),
            ),
            _ => return literal(expression),
        })
    }

    fn arguments(&self, arguments: &[Argument<'_>]) -> Option<Vec<Value>> {
        arguments
            .iter()
            .map(|arg| self.value(arg.as_expression()?))
            .collect()
    }
    fn trial(&self, object: &ObjectExpression<'_>) -> Trial {
        object
            .properties
            .iter()
            .rev()
            .find_map(|property| {
                let value = match property {
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        match spread.argument.get_inner_expression() {
                            Expression::ObjectExpression(object) => self.trial(object),
                            _ => Trial::Unknown,
                        }
                    }
                    ObjectPropertyKind::ObjectProperty(property)
                        if property.key.as_expression().is_some() =>
                    {
                        Trial::Unknown
                    }
                    ObjectPropertyKind::ObjectProperty(property)
                        if static_key(&property.key, "trial") =>
                    {
                        match property.value.get_inner_expression() {
                            Expression::BooleanLiteral(value) => Trial::Literal(value.value),
                            Expression::Identifier(id) => {
                                self.symbol(id).map_or(Trial::Unknown, Trial::Binding)
                            }
                            _ => Trial::Unknown,
                        }
                    }
                    _ => Trial::Absent,
                };
                (!matches!(value, Trial::Absent)).then_some(value)
            })
            .unwrap_or_default()
    }
}

pub(super) fn static_key(key: &PropertyKey<'_>, expected: &str) -> bool {
    matches!(
        key,
        PropertyKey::StaticIdentifier(_) | PropertyKey::StaticStringLiteral(_)
    ) && key.static_name().is_some_and(|name| name == expected)
}

fn literal(expression: &Expression<'_>) -> Option<Value> {
    Some(match expression {
        Expression::BooleanLiteral(value) => Value::Boolean(value.value),
        Expression::StringLiteral(literal) => Value::Text(literal.value.as_str()?.into()),
        Expression::NumericLiteral(number) => Value::Number(number.value),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            let Expression::NumericLiteral(number) = unary.argument.get_inner_expression() else {
                return None;
            };
            Value::Number(-number.value)
        }
        Expression::NullLiteral(_) | Expression::RegExpLiteral(_) => Value::Other,
        _ => return None,
    })
}
