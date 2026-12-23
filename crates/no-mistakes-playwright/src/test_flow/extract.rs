use super::syntax::{fixture, Syntax};
use super::tags::{call_is_smoke, named_suite, smoke_suite};
use super::{FileFacts, Test};
use crate::schema::ImportRef;
use no_mistakes_ts_facts::extract::ImportedBinding;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, CallExpression, Class, Declaration,
    ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression, Function, Program,
    Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{NodeId, ScopeFlags, Semantic};
pub fn collect<'ast>(
    program: &'ast Program<'ast>,
    source: &str,
    semantic: &Semantic<'ast>,
    imports: &[ImportedBinding],
    tests: bool,
    packages: Option<&std::collections::BTreeSet<String>>,
) -> FileFacts {
    let scope = semantic.scoping();
    let syntax = Syntax {
        semantic,
        packages,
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
        facts: consts::initial_facts(program, semantic),
        smoke_suites: Vec::new(),
    };
    super::functions::collect(&visitor.syntax, program, &mut visitor.facts);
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
    fn visit_function(&mut self, function: &Function<'ast>, flags: ScopeFlags) {
        self.in_named_suite(function.node_id(), |visitor| {
            walk::walk_function(visitor, function, flags);
        });
    }
    fn visit_arrow_function_expression(&mut self, function: &ArrowFunctionExpression<'ast>) {
        self.in_named_suite(function.node_id(), |visitor| {
            walk::walk_arrow_function_expression(visitor, function);
        });
    }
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
                // Inline setup callbacks without browser fixtures have no page effects.
                // Opaque callbacks still need registrar proof for diagnostics.
                if test.page.is_some() || test.context.is_some() || test.opaque_callback {
                    self.facts.tests.push(test);
                }
                return;
            }
            walk::walk_call_expression(self, call);
        }
    }
}
impl<'ast> Collector<'_, 'ast> {
    fn in_named_suite(&mut self, function: NodeId, visit: impl FnOnce(&mut Self)) {
        let depth = self.smoke_suites.len();
        self.smoke_suites
            .extend(named_suite(&self.syntax, function));
        visit(self);
        self.smoke_suites.truncate(depth);
    }
    fn test(&self, call: &CallExpression<'ast>) -> Option<Test> {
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
        let (params, body, opaque_callback) = match callback {
            Expression::ArrowFunctionExpression(callback) => (
                Some(callback.params.as_ref()),
                match &callback.body {
                    ArrowFunctionBody::FunctionBody(body) => {
                        self.syntax.statements(&body.statements)
                    }
                    body => self.syntax.concise_body(body.as_expression()?),
                },
                false,
            ),
            Expression::FunctionExpression(callback) if !callback.generator => (
                Some(callback.params.as_ref()),
                self.syntax.statements(&callback.body.as_ref()?.statements),
                false,
            ),
            Expression::Identifier(_)
            | Expression::ConditionalExpression(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_) => (self.syntax.browser_params(callback), None, true),
            _ => return None,
        };
        let pattern = params
            .and_then(|params| params.items.first())
            .map(|param| &param.pattern);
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
}
mod consts;
mod registrar;
