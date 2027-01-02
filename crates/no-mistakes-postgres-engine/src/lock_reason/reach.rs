use super::Collector;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, ExportDefaultDeclarationKind, Expression,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_span::GetSpan;

impl<'a> Collector<'_> {
    /// Declarations and class fields record their own value.
    pub(super) fn record_sole_value(&mut self, statement: &Statement<'a>) {
        let value = match statement {
            Statement::ReturnStatement(stmt) => stmt.argument.as_ref(),
            Statement::ExpressionStatement(stmt) => match &stmt.expression {
                Expression::AssignmentExpression(assignment) => Some(&assignment.right),
                _ => None,
            },
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(_)
                | ExportDefaultDeclarationKind::ClassDeclaration(_)
                | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => None,
                value => value.as_expression(),
            },
            _ => None,
        };
        self.record_sole_arrows(value);
    }

    /// The arrow that `value` is, and each concise arrow that it returns.
    pub(super) fn record_sole_arrows(&mut self, value: Option<&Expression<'a>>) {
        let mut value = value.map(unwrap_ts_wrappers);
        while let Some(Expression::ArrowFunctionExpression(arrow)) = value {
            let start = self.leading_comment_start(arrow.span.start);
            self.syntax.sole_arrows.insert(start);
            value = arrow.get_expression().map(unwrap_ts_wrappers);
        }
    }

    pub(super) fn record_fragment_exports(&mut self, statement: &Statement<'a>) {
        let Statement::ExportDeclaration(export) = statement else {
            return;
        };
        let Declaration::VariableDeclaration(decl) = &export.declaration else {
            return;
        };
        if decl.kind == VariableDeclarationKind::Const {
            for binding in &decl.declarations {
                if let Some(Expression::TaggedTemplateExpression(tag)) = &binding.init {
                    if tag.quasi.expressions.is_empty() {
                        self.syntax
                            .fragment_exports
                            .push((tag.span.start, tag.span.end));
                    }
                }
            }
        }
    }

    pub(super) fn record_declared_text(&mut self, declaration: &VariableDeclaration<'a>) {
        for declarator in &declaration.declarations {
            let BindingPattern::BindingIdentifier(name) = &declarator.id else {
                continue;
            };
            let text = declarator.init.as_ref().map(unwrap_ts_wrappers);
            let text = text.filter(|value| {
                // A hole of a plain template can hold text from elsewhere.
                match value {
                    Expression::TemplateLiteral(template) => template.expressions.is_empty(),
                    Expression::StringLiteral(_) | Expression::TaggedTemplateExpression(_) => true,
                    _ => false,
                }
            });
            self.syntax.declared_text.push((
                name.span.start,
                text.map(|value| (value.span().start, value.span().end)),
            ));
        }
    }

    pub(super) fn record_append(&mut self, call: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        if member.property.name != "append" {
            return;
        }
        if let Some(argument) = call.arguments.first() {
            self.syntax
                .appends
                .insert(call.span.end, (call.span.start, argument.span().start));
        }
    }
}
