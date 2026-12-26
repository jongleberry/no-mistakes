use super::{LowerError, Statement as Event, Trial, Value};
use crate::schema::ImportRef;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Expression, IdentifierReference, Statement};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::GetSpan;

mod callback;
mod control_flow;
mod lower;
mod patterns;
mod record;
mod registrar;
pub(super) use patterns::collect_all_for_of_symbols;
use record::literal;
pub(super) use record::static_key;
pub(super) use registrar::{custom_fixtures, fixture};

pub(super) struct Syntax<'a, 'ast> {
    pub packages: Option<&'a std::collections::BTreeSet<String>>,
    pub semantic: &'a Semantic<'ast>,
    pub imports: FxHashMap<SymbolId, ImportRef>,
    pub newlines: Vec<usize>,
    pub hook_objects: no_mistakes_ts_facts::fx::FxHashSet<SymbolId>,
    pub loop_head_symbols: no_mistakes_ts_facts::fx::FxHashSet<SymbolId>,
}

impl Syntax<'_, '_> {
    pub fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        let scope = self.semantic.scoping();
        let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
        (!scope.symbol_is_mutated(symbol)).then_some(symbol)
    }

    pub fn loop_head_symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        let symbol = self
            .semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()?;
        self.loop_head_symbols.contains(&symbol).then_some(symbol)
    }

    pub fn is_read(&self, id: &IdentifierReference<'_>) -> bool {
        id.reference_id
            .get()
            .is_some_and(|r| self.semantic.scoping().get_reference(r).is_read())
    }

    pub fn is_hook_object(&self, id: &IdentifierReference<'_>) -> bool {
        id.reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
            .is_some_and(|symbol| self.hook_objects.contains(&symbol))
    }

    pub fn line(&self, offset: u32) -> u32 {
        1 + self
            .newlines
            .partition_point(|&newline| newline < offset as usize) as u32
    }

    pub fn statements(&self, statements: &[Statement<'_>]) -> Result<Vec<Event>, LowerError> {
        let mut output = Vec::new();
        for statement in statements {
            match statement {
                Statement::EmptyStatement(_)
                | Statement::TSTypeAliasDeclaration(_)
                | Statement::TSInterfaceDeclaration(_) => {}
                Statement::ExpressionStatement(expression) => {
                    let value = self.value(&expression.expression)?;
                    output.push(Event::Call(self.line(expression.span.start), value));
                }
                Statement::VariableDeclaration(declaration) => {
                    let line = self.line(declaration.span.start);
                    if !declaration.kind.is_const() {
                        return Err(LowerError {
                            line,
                            reason: "could not lower a mutable variable declaration",
                        });
                    }
                    for item in &declaration.declarations {
                        let item_line = self.line(item.span.start);
                        let target = self.binding_target(&item.id, item_line)?;
                        let init = item.init.as_ref().ok_or(LowerError {
                            line: item_line,
                            reason: "could not lower a variable declaration without an initializer",
                        })?;
                        output.push(Event::Bind(target, item_line, self.value(init)?));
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
        Ok(output)
    }

    pub fn concise_body(&self, expression: &Expression<'_>) -> Result<Vec<Event>, LowerError> {
        Ok(vec![Event::Return(
            self.line(expression.span().start),
            self.expression(expression.get_inner_expression(), true)?,
        )])
    }

    pub fn value(&self, expression: &Expression<'_>) -> Result<Value, LowerError> {
        self.expression(expression.get_inner_expression(), false)
    }

    fn expression(&self, expression: &Expression<'_>, awaited: bool) -> Result<Value, LowerError> {
        Ok(match expression {
            Expression::Identifier(id) => match self.symbol(id) {
                Some(symbol) => self
                    .imports
                    .get(&symbol)
                    .map_or(Value::Binding(symbol), |import| {
                        Value::Import(import.clone())
                    }),
                None if self.is_hook_object(id) => Value::OpaqueFixture,
                None => self
                    .loop_head_symbol(id)
                    .map_or(Value::Other, Value::Binding),
            },
            Expression::ThisExpression(_) => Value::This,
            Expression::StaticMemberExpression(member) if !member.optional => Value::Member(
                Box::new(self.value(&member.object)?),
                member.property.name.to_string(),
            ),
            Expression::AwaitExpression(await_expr) => {
                let inner = await_expr.argument.get_inner_expression();
                if matches!(
                    inner,
                    Expression::CallExpression(_) | Expression::AwaitExpression(_)
                ) {
                    return self.expression(inner, true);
                }
                Value::Await(Box::new(self.value(inner)?))
            }
            Expression::CallExpression(call) if !call.optional => {
                if let Some(method) =
                    callback::console_method(call, self.semantic).filter(|_| !awaited)
                {
                    let args = self.arguments(&call.arguments)?;
                    return Ok(Value::ConsoleLog(method.into(), args));
                }
                if let Some(promise_all) = self.promise_all(call, awaited) {
                    return promise_all;
                }
                let callee = Box::new(self.value(&call.callee)?);
                Value::Call(callee, self.arguments(&call.arguments)?, awaited)
            }
            Expression::NewExpression(call) => Value::New(
                Box::new(self.value(&call.callee)?),
                self.arguments(&call.arguments)?,
            ),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                Value::Callback(
                    super::containers::collect(self, expression, Trial::Absent).references,
                    callback::param_use(expression, self.semantic),
                )
            }
            Expression::ObjectExpression(object) => {
                let mut facts = super::containers::collect(self, expression, self.trial(object));
                facts.record = self.record(object);
                Value::Container(Box::new(facts))
            }
            Expression::ArrayExpression(array) => {
                let mut facts = super::containers::collect(self, expression, Trial::Absent);
                facts.elements = self.array_elements(array);
                Value::Container(Box::new(facts))
            }
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                let text = template
                    .quasis
                    .first()
                    .and_then(|quasi| quasi.value.cooked)
                    .and_then(|cooked| cooked.as_str())
                    .ok_or_else(|| self.lower_err_for_expr(expression))?;
                Value::Text(text.into())
            }
            Expression::TemplateLiteral(template) => Value::Template(
                super::containers::collect(self, expression, Trial::Absent).operations,
                self.template_parts(template),
            ),
            _ => {
                return literal(expression).ok_or_else(|| self.lower_err_for_expr(expression));
            }
        })
    }
}
