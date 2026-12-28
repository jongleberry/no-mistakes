use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, List, UNKNOWN};
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use oxc_ast::ast::{
    Argument, BinaryExpression, CallExpression, ChainElement, Expression, LogicalExpression,
    MemberExpression, TemplateLiteral,
};
use oxc_ast_visit::walk;
use oxc_syntax::operator::BinaryOperator;

impl<'a> Lowerer<'_> {
    pub(super) fn expression(&mut self, expression: &Expression<'a>) -> ExprId {
        match expression {
            Expression::TSAsExpression(cast) => {
                let value = self.expression(&cast.expression);
                self.typed_as(value, &cast.type_annotation)
            }
            Expression::TSTypeAssertion(cast) => {
                let value = self.expression(&cast.expression);
                self.typed_as(value, &cast.type_annotation)
            }
            Expression::ConditionalExpression(conditional) => {
                self.expression(&conditional.test);
                let branches = [&conditional.consequent, &conditional.alternate];
                let values = branches.map(|branch| self.expression(branch));
                let values = self.file.push_list(values);
                self.push(Expr::Union(values))
            }
            Expression::LogicalExpression(logical) => self.logical(logical),
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .iter()
                .fold(UNKNOWN, |_, item| self.expression(item)),
            Expression::AssignmentExpression(assignment) => self.assignment(assignment),
            Expression::UpdateExpression(update) => self.update(update),
            Expression::ArrayExpression(array) => self.array(array),
            Expression::ObjectExpression(object) => self.object(object),
            Expression::ArrowFunctionExpression(arrow) => self.arrow(arrow),
            Expression::FunctionExpression(function) => self.function(function).unwrap_or(UNKNOWN),
            Expression::ClassExpression(class) => self.class(class),
            Expression::NewExpression(new) => {
                let callee = self.expression(&new.callee);
                let arguments = self.arguments(&new.arguments);
                self.effect(Expr::New(callee, arguments))
            }
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.call(call),
                ChainElement::TSNonNullExpression(inner) => self.expression(&inner.expression),
                element => element
                    .as_member_expression()
                    .map_or(UNKNOWN, |member| self.member(member)),
            },
            expression => self.simple_expression(expression),
        }
    }

    /// Literals, names, and syntax that passes on the value inside it.
    fn simple_expression(&mut self, expression: &Expression<'a>) -> ExprId {
        match expression {
            Expression::StringLiteral(literal) => self.literal(&js_literal(literal)),
            Expression::NumericLiteral(number) => self.literal(&number.value.to_string()),
            Expression::BooleanLiteral(boolean) => {
                self.literal(if boolean.value { "true" } else { "false" })
            }
            Expression::TemplateLiteral(template) => self.template(template),
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                self.concatenation(binary)
            }
            Expression::Identifier(identifier) => self.read(identifier.name.as_str()),
            Expression::ThisExpression(_) => self.push(Expr::This(self.context.this)),
            Expression::Super(_) => match self.context.class {
                Some(class) => self.push(Expr::Super(class, self.context.this)),
                None => UNKNOWN,
            },
            Expression::ParenthesizedExpression(inner) => self.expression(&inner.expression),
            Expression::TSNonNullExpression(inner) => self.expression(&inner.expression),
            Expression::TSInstantiationExpression(inner) => self.expression(&inner.expression),
            Expression::TSSatisfiesExpression(inner) => self.expression(&inner.expression),
            Expression::AwaitExpression(inner) => self.expression(&inner.argument),
            Expression::ImportExpression(import) => {
                let import_name = self.text("import");
                let callee = self.push(Expr::Global(import_name));
                let source = self.expression(&import.source);
                let arguments = self.file.push_list([source]);
                self.effect(Expr::Call(callee, arguments))
            }
            expression => {
                if let Some(member) = expression.as_member_expression() {
                    return self.member(member);
                }
                walk::walk_expression(self, expression);
                UNKNOWN
            }
        }
    }

    fn template(&mut self, template: &TemplateLiteral<'a>) -> ExprId {
        if let [only] = template.quasis.as_slice() {
            return self.literal(&template_quasi_text(only));
        }
        // Texts and expressions alternate.
        let parts = self.list(0..template.quasis.len() * 2, |lowerer, index| {
            if index % 2 == 0 {
                Some(lowerer.literal(&template_quasi_text(&template.quasis[index / 2])))
            } else {
                let expression = template.expressions.get(index / 2)?;
                Some(lowerer.expression(expression))
            }
        });
        self.push(Expr::Concat(parts))
    }

    fn concatenation(&mut self, binary: &BinaryExpression<'a>) -> ExprId {
        let parts = [&binary.left, &binary.right].map(|side| self.expression(side));
        let parts = self.file.push_list(parts);
        self.push(Expr::Concat(parts))
    }

    fn logical(&mut self, logical: &LogicalExpression<'a>) -> ExprId {
        let left = self.expression(&logical.left);
        let right = self.expression(&logical.right);
        self.push(Expr::Logical(logical.operator, left, right))
    }

    fn call(&mut self, call: &CallExpression<'a>) -> ExprId {
        let callee = self.expression(&call.callee);
        let arguments = self.arguments(&call.arguments);
        if crate::property_writes::mutates(call, "page") {
            if let Some(&target) = self.file.list(arguments).first() {
                self.effect(Expr::FixturePageWrite(target));
            }
        }
        let id = self.effect(Expr::Call(callee, arguments));
        let goto = matches!(self.file.expressions[callee as usize],
            Expr::Member(_, name) if self.file.text(name) == "goto");
        self.file.has_goto |= goto;
        let path = crate::playwright_urls::callee::helper_path(&call.callee);
        if goto || path.is_some() {
            let newlines = self.newlines.get_or_init(|| {
                self.source
                    .match_indices('\n')
                    .map(|(i, _)| i as u32)
                    .collect()
            });
            let line = newlines.partition_point(|&offset| offset < call.span.start);
            self.file.lines.push((id, line as u32 + 1));
        }
        if let Some(path) = path {
            let name = self.text(&path);
            self.file.callees.push((id, name));
        }
        id
    }

    fn arguments(&mut self, arguments: &[Argument<'a>]) -> List {
        self.list(arguments, |lowerer, argument| {
            Some(match argument {
                Argument::SpreadElement(spread) => {
                    let value = lowerer.expression(&spread.argument);
                    lowerer.push(Expr::Spread(value))
                }
                argument => lowerer.expression(argument.to_expression()),
            })
        })
    }

    pub(super) fn member(&mut self, member: &MemberExpression<'a>) -> ExprId {
        let object = self.expression(member.object());
        match member {
            MemberExpression::ComputedMemberExpression(computed) => {
                let index = self.expression(&computed.expression);
                self.push(Expr::Index(object, index))
            }
            MemberExpression::StaticMemberExpression(fixed) => {
                let name = self.text(fixed.property.name.as_str());
                self.push(Expr::Member(object, name))
            }
            MemberExpression::PrivateFieldExpression(private) => {
                let name = self.text(&format!("#{}", private.field.name));
                self.push(Expr::Member(object, name))
            }
        }
    }
}
