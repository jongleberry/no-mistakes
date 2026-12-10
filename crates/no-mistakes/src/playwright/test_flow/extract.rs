use super::syntax::{static_key, Syntax};
use super::{FileFacts, Test};
use crate::codebase::dependencies::extract::ImportedBinding;
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

pub(crate) fn collect<'ast>(
    program: &'ast Program<'ast>,
    source: &str,
    semantic: &Semantic<'ast>,
    imports: &[ImportedBinding],
    tests: bool,
) -> FileFacts {
    let scope = semantic.scoping();
    let syntax = Syntax {
        semantic,
        imports: imports
            .iter()
            .filter(|item| !item.is_type_only)
            .filter_map(|item| {
                let symbol =
                    scope.get_binding(scope.root_scope_id(), item.local.as_str().into())?;
                Some((symbol, ImportRef::new(&item.specifier, &item.imported)))
            })
            .collect(),
        newlines: source.match_indices('\n').map(|(index, _)| index).collect(),
    };
    let mut visitor = Collector {
        syntax,
        tests,
        facts: FileFacts::default(),
    };
    if tests {
        visitor.visit_program(program);
    } else {
        for statement in &program.body {
            match statement {
                Statement::ClassDeclaration(class) => visitor.visit_class(class),
                Statement::ExportDeclaration(export) => {
                    if let Declaration::ClassDeclaration(class) = &export.declaration {
                        visitor.visit_class(class);
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::ClassDeclaration(class) =
                        &export.declaration
                    {
                        visitor.visit_class(class);
                    }
                }
                _ => {}
            }
        }
    }
    visitor.facts
}

struct Collector<'a, 'ast> {
    syntax: Syntax<'a, 'ast>,
    tests: bool,
    facts: FileFacts,
}

impl<'ast> Visit<'ast> for Collector<'_, 'ast> {
    fn visit_class(&mut self, class: &Class<'ast>) {
        if let Some(id) = &class.id {
            let scope = self.syntax.semantic.scoping();
            if id.symbol_id.get() == scope.get_binding(scope.root_scope_id(), id.name) {
                if let Some(facts) = super::classes::collect(&self.syntax, class) {
                    self.facts.classes.insert(id.name.to_string(), facts);
                }
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if self.tests {
            if let Some(test) = self.test(call) {
                self.facts.tests.push(test);
                return;
            }
            walk::walk_call_expression(self, call);
        }
    }
}

impl Collector<'_, '_> {
    fn test(&self, call: &CallExpression<'_>) -> Option<Test> {
        if call.optional {
            return None;
        }
        let callee = match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(member)
                if !member.optional && member.property.name == "only" =>
            {
                &member.object
            }
            expression => expression,
        };
        let super::Value::Import(registrar) = self.syntax.value(callee)? else {
            return None;
        };
        let (params, body) = match call.arguments.last()?.as_expression()? {
            Expression::ArrowFunctionExpression(callback) => (
                &callback.params,
                &callback.body.as_function_body()?.statements,
            ),
            Expression::FunctionExpression(callback) if !callback.generator => {
                (&callback.params, &callback.body.as_ref()?.statements)
            }
            _ => return None,
        };
        let pattern = params.items.first().map(|param| &param.pattern);
        let (page, context) = (fixture(pattern, "page"), fixture(pattern, "context"));
        Some(Test {
            registrar,
            page,
            context,
            line: self.syntax.line(call.span.start),
            smoke: smoke_title(call) || call.arguments.iter().any(smoke_details),
            body: self.syntax.statements(body)?,
        })
    }
}

fn fixture(pattern: Option<&BindingPattern<'_>>, name: &str) -> Option<SymbolId> {
    let BindingPattern::ObjectPattern(pattern) = pattern? else {
        return None;
    };
    pattern.properties.iter().find_map(|field| {
        if !static_key(&field.key, name) {
            return None;
        }
        let BindingPattern::BindingIdentifier(id) = &field.value else {
            return None;
        };
        id.symbol_id.get()
    })
}

fn smoke_details(arg: &Argument<'_>) -> bool {
    let Argument::ObjectExpression(details) = arg else {
        return false;
    };
    details.properties.iter().any(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        if !static_key(&property.key, "tag") {
            return false;
        }
        match &property.value {
            Expression::StringLiteral(tag) => tag.value == "@smoke",
            Expression::ArrayExpression(tags) => tags.elements.iter().any(|tag| {
                matches!(tag, ArrayExpressionElement::StringLiteral(tag) if tag.value == "@smoke")
            }),
            _ => false,
        }
    })
}

fn smoke_title(call: &CallExpression<'_>) -> bool {
    matches!(call.arguments.first(), Some(Argument::StringLiteral(title))
        if title.value.as_str().is_some_and(|title| title.split_whitespace().any(|word| word == "@smoke")))
}
