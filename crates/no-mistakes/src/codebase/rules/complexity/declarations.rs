//! Body-independent enclosing declaration spans collected during the shared `oxc` pass.

#[path = "declarations_condition.rs"]
mod condition;
#[path = "declarations_naming.rs"]
mod naming;

use naming::{is_anonymous_callable_or_class, property_key_name};
use oxc_ast::ast::{Expression, FunctionBody, Program, PropertyKey};
use oxc_ast_visit::{walk, Visit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TsDeclarationSpan {
    pub(crate) name: String,
    pub(crate) start_line: usize,
    pub(crate) end_line: usize,
}

pub(crate) fn collect_ts_declarations(
    program: &Program<'_>,
    source: &str,
) -> Vec<TsDeclarationSpan> {
    let line_starts = std::iter::once(0)
        .chain(crate::text::js_line_breaks(source).map(|(_, end)| end))
        .collect();
    let mut collector = Collector {
        source,
        line_starts,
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
    line_starts: Vec<usize>,
    scope: Vec<String>,
    branches: Vec<(&'static str, Option<&'a Expression<'a>>)>,
    comments: &'s [oxc_ast::ast::Comment],
    pending_name: Option<String>,
    spans: Vec<TsDeclarationSpan>,
}

impl<'a> Collector<'_, 'a> {
    fn line_of(&self, offset: u32) -> usize {
        self.line_starts
            .partition_point(|&start| start <= (offset as usize).min(self.source.len()))
    }

    fn record(&mut self, local: String, start: u32, end: u32, walk_body: impl FnOnce(&mut Self)) {
        let name = if self.scope.is_empty() {
            local.clone()
        } else {
            format!("{}::{local}", self.scope.join("::"))
        };
        let end_offset = end.saturating_sub(1).max(start);
        self.spans.push(TsDeclarationSpan {
            name,
            start_line: self.line_of(start),
            end_line: self.line_of(end_offset),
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
            walk::walk_function_body(this, body)
        });
    }
}

#[path = "declarations_visit.rs"]
mod visitor;

#[cfg(test)]
#[path = "declarations_tests.rs"]
mod tests;
