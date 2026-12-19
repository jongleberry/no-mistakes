//! Body-independent enclosing declaration spans collected during the shared `oxc` pass.

#[path = "declarations_condition.rs"]
mod condition;
#[path = "declarations_naming.rs"]
mod naming;

use crate::model::{DeclarationSpan, LineIndex};
use naming::{is_anonymous_callable_or_class, property_key_name};
use oxc_ast::ast::{Expression, FunctionBody, Program, PropertyKey};
use oxc_ast_visit::{walk, Visit};

pub fn collect_ts_declarations(program: &Program<'_>, source: &str) -> Vec<DeclarationSpan> {
    let mut collector = Collector {
        source,
        lines: LineIndex::new(source),
        scope: Vec::new(),
        branches: Vec::new(),
        comments: &program.comments,
        pending_name: None,
        spans: Vec::new(),
    };
    collector.visit_program(program);
    collector.spans
}

struct Collector<'s, 'a> {
    source: &'s str,
    lines: LineIndex,
    scope: Vec<String>,
    branches: Vec<(&'static str, Option<&'a Expression<'a>>)>,
    comments: &'s [oxc_ast::ast::Comment],
    pending_name: Option<String>,
    spans: Vec<DeclarationSpan>,
}

impl<'a> Collector<'_, 'a> {
    fn record(&mut self, local: String, start: u32, end: u32, walk_body: impl FnOnce(&mut Self)) {
        let name = if self.scope.is_empty() {
            local.clone()
        } else {
            format!("{}::{local}", self.scope.join("::"))
        };
        self.spans.push(DeclarationSpan {
            name,
            start_line: self.lines.line_of(start),
            end_line: self.lines.end_line_of(start, end),
        });
        self.with_scope(Some(local), walk_body);
    }

    fn with_scope(&mut self, scope: Option<String>, f: impl FnOnce(&mut Self)) {
        if let Some(name) = scope {
            self.scope.push(name);
            f(self);
            self.scope.pop();
        } else {
            f(self);
        }
    }

    fn walk_named(&mut self, name: Option<String>, expr: &Expression<'a>) {
        if is_anonymous_callable_or_class(expr) {
            self.pending_name = name;
            walk::walk_expression(self, expr);
            self.pending_name = None;
        } else {
            self.with_scope(name, |this| walk::walk_expression(this, expr));
        }
    }

    fn member(
        &mut self,
        kind: Option<&str>,
        key: &PropertyKey<'a>,
        span: (u32, u32),
        body: &FunctionBody<'a>,
    ) {
        let name = property_key_name(key, self.source).unwrap_or_else(|| "method".to_owned());
        let local = kind.map_or(name.clone(), |prefix| format!("{prefix} {name}"));
        self.record(local, span.0, span.1, |this| {
            walk::walk_function_body(this, body);
        });
    }
}

#[path = "declarations_visit.rs"]
mod visitor;
