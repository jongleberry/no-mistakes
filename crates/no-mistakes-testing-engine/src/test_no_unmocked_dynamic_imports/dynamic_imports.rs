mod aliases;
mod bindings;
mod bun;
pub mod setup;
mod syntax;
pub use bindings::{framework_export, ReceiverImport};

pub use setup::Rejected;
pub use setup::SetupReachability;

use oxc_ast::ast::{
    Argument, CallExpression, Expression, ImportExpression, Program, TSImportEqualsDeclaration,
    TemplateLiteral, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashSet;

#[derive(Clone)]
pub struct DynamicImport {
    pub offset: u32,
    pub deferred: bool,
    pub specifier: Option<String>,
    pub line: usize,
}

#[derive(Clone, Default)]
pub struct TestFacts {
    pub bun: bun::Bun,
    /// Calls with imported receivers need the prepared graph to confirm a re-export.
    pub receiver_imports: Vec<(usize, ReceiverImport)>,
    pub dynamic_imports: Vec<DynamicImport>,
    pub mock_specifiers: Vec<String>,
    /// Low-effort setup shapes recorded during the shared program walk.
    pub setup_reachability: SetupReachability,
}

pub struct Collector<'s> {
    source: &'s str,
    facts: TestFacts,
    /// Byte offsets (`Span::start`) of `ImportExpression`s used as the first argument of a
    /// mock call, e.g. `vi.mock(import("./dep"), factory)`. These are type carriers for the
    /// mocked module, not runtime dynamic imports, so `visit_import_expression` skips
    /// recording them into `TestFacts.dynamic_imports`. See issue #506.
    mock_import_starts: HashSet<u32>,
    reachability: setup::Scan<'s>,
}

impl<'s> Collector<'s> {
    pub fn new(
        source: &'s str,
        program: &Program<'_>,
        semantic: Option<&oxc_semantic::Semantic<'_>>,
    ) -> Self {
        Self {
            source,
            facts: TestFacts {
                bun: semantic
                    .map(|s| bun::collect(source, s))
                    .unwrap_or_default(),
                ..Default::default()
            },
            mock_import_starts: HashSet::new(),
            reachability: setup::Scan::new(source, program, semantic),
        }
    }

    pub fn into_facts(self) -> TestFacts {
        let mut facts = self.facts;
        facts.setup_reachability = self.reachability.into_reachability();
        facts
            .setup_reachability
            .accepted_mocks
            .extend(facts.bun.deferred());
        facts
    }

    pub fn record_import_expression(&mut self, import: &ImportExpression<'_>, deferred: bool) {
        self.reachability.record_import(import);
        if self.mock_import_starts.contains(&import.span.start) {
            return;
        }
        let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
            self.source,
            import.span.start as usize,
        ) as usize;
        self.facts.dynamic_imports.push(DynamicImport {
            offset: import.span.start,
            deferred: deferred && !self.facts.bun.eager.contains(&import.span.start),
            specifier: string_expr(&import.source),
            line,
        });
    }

    pub fn record_variable_declarator(&mut self, declarator: &VariableDeclarator<'_>) {
        self.reachability.record_declarator(declarator);
    }

    pub fn record_import_equals(&mut self, declaration: &TSImportEqualsDeclaration<'_>) {
        self.reachability.record_import_equals(declaration);
    }

    pub fn record_call_expression(&mut self, call: &CallExpression<'_>) {
        self.reachability.record_call(call);
        let Some(method @ ("mock" | "doMock" | "unstable_mockModule" | "setMock")) =
            self.reachability.mock_method(call)
        else {
            return;
        };
        let Some(first) = call.arguments.first() else {
            return;
        };
        let previous = self.facts.mock_specifiers.len();
        if let Some(specifier) = string_arg(first) {
            self.facts.mock_specifiers.push(specifier);
        } else if matches!(method, "mock" | "doMock") {
            if let Argument::ImportExpression(import) = first {
                if let Some(specifier) = string_expr(&import.source) {
                    self.facts.mock_specifiers.push(specifier);
                    self.mock_import_starts.insert(import.span.start);
                }
            }
        }
        if self.facts.mock_specifiers.len() != previous {
            self.record_receiver(call);
        }
    }

    fn record_receiver(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let Expression::Identifier(object) = &member.object else {
            return;
        };
        if let Some(origin) = object
            .reference_id
            .get()
            .and_then(|id| self.reachability.bindings.pending.get(&id))
        {
            let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            );
            self.facts
                .receiver_imports
                .push((line as usize, origin.clone()));
        }
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.record_import_expression(import, false);
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call_expression(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        self.record_variable_declarator(declarator);
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_ts_import_equals_declaration(&mut self, declaration: &TSImportEqualsDeclaration<'a>) {
        self.record_import_equals(declaration);
        walk::walk_ts_import_equals_declaration(self, declaration);
    }
}

fn string_arg(arg: &Argument<'_>) -> Option<String> {
    match arg {
        Argument::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Argument::TemplateLiteral(t) => static_template(t),
        _ => None,
    }
}

fn string_expr(expr: &Expression<'_>) -> Option<String> {
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) => static_template(t),
        _ => None,
    }
}

fn static_template(template: &TemplateLiteral<'_>) -> Option<String> {
    if !template.expressions.is_empty() {
        return None;
    }
    let mut value = String::new();
    for quasi in &template.quasis {
        value.push_str(no_mistakes_ts_facts::ast::template_quasi_text(quasi).as_ref());
    }
    Some(value)
}
