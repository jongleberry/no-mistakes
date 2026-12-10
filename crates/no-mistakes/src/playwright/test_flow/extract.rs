use super::syntax::{static_key, Syntax};
use super::tags::{call_is_smoke, smoke_suite};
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
        smoke_suites: Vec::new(),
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
                    visitor.visit_export_default_declaration(export);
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
    smoke_suites: Vec<ImportRef>,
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

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'ast>) {
        let ExportDefaultDeclarationKind::ClassDeclaration(class) = &export.declaration else {
            let mut expression = export
                .declaration
                .as_expression()
                .map(Expression::get_inner_expression);
            while let Some(Expression::AwaitExpression(awaited)) = expression {
                expression = Some(awaited.argument.get_inner_expression());
            }
            if let Some(Expression::CallExpression(call)) = expression {
                self.visit_call_expression(call);
            }
            return;
        };
        if class.id.is_some() {
            self.visit_class(class);
        } else if let Some(facts) = super::classes::collect(&self.syntax, class) {
            self.facts.classes.insert("default".into(), facts);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if self.tests {
            if let Some((registrar, callback)) = smoke_suite(&self.syntax, call) {
                self.smoke_suites.push(registrar);
                self.visit_expression(callback);
                self.smoke_suites.pop();
                return;
            }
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
        if call.optional || call.arguments.len() < 2 {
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
        let (registrar, registrar_factory) = self.registrar(callee)?;
        let callback = call
            .arguments
            .last()?
            .as_expression()?
            .get_inner_expression();
        let (params, body) = match callback {
            Expression::ArrowFunctionExpression(callback) => (
                Some(&callback.params),
                match &callback.body {
                    ArrowFunctionBody::FunctionBody(body) => {
                        self.syntax.statements(&body.statements)
                    }
                    body => self.syntax.concise_body(body.as_expression()?),
                },
            ),
            Expression::FunctionExpression(callback) if !callback.generator => (
                Some(&callback.params),
                self.syntax.statements(&callback.body.as_ref()?.statements),
            ),
            Expression::Identifier(_) => (None, None),
            _ => return None,
        };
        let pattern = params
            .and_then(|params| params.items.first())
            .map(|param| &param.pattern);
        let opaque_callback = params.is_none();
        let (page, context) = (fixture(pattern, "page"), fixture(pattern, "context"));
        Some(Test {
            registrar,
            registrar_factory,
            page,
            context,
            line: self.syntax.line(call.span.start),
            smoke: call_is_smoke(call),
            smoke_suites: self.smoke_suites.clone(),
            body,
            opaque_callback,
        })
    }
    fn registrar(&self, callee: &Expression<'_>) -> Option<(ImportRef, bool)> {
        let (callee, factory) = match callee.get_inner_expression() {
            Expression::CallExpression(factory) if !factory.optional => (&factory.callee, true),
            _ => (callee, false),
        };
        if !factory {
            if let Some(import) = self.syntax.bound_registrar_factory(callee) {
                return Some((import, true));
            }
        }
        let super::Value::Import(import) = self.syntax.value(callee)? else {
            return None;
        };
        Some((import, factory))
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
