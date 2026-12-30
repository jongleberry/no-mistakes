//! Per-function McCabe cyclomatic complexity walk over an already-parsed `oxc` AST.

pub mod declarations;
mod naming;
mod visit;

use crate::model::{
    callable_fingerprint, disambiguate_duplicate_names, AnonymousNamer, ComplexityOptions,
    FunctionComplexity, LineIndex,
};
use naming::{is_anonymous_callable, is_anonymous_class, property_key_name};
use oxc_ast::ast::{Decorator, Expression, Program, PropertyKey};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

pub(super) struct Frame {
    pub(super) name: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
    pub(super) complexity: u32,
}

pub(super) struct TsComplexityCollector<'s> {
    pub(super) file: &'s str,
    pub(super) source: &'s str,
    pub(super) lines: LineIndex,
    pub(super) options: ComplexityOptions,
    pub(super) scope_stack: Vec<String>,
    pub(super) anon_namer: AnonymousNamer,
    pub(super) pending_name: Option<String>,
    pub(super) stack: Vec<Frame>,
    pub(super) finished: Vec<(FunctionComplexity, (u32, u32))>,
}

impl TsComplexityCollector<'_> {
    pub(super) fn bump(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            top.complexity = top.complexity.saturating_add(1);
        }
    }

    pub(super) fn bump_if_optional(&mut self, optional: bool) {
        if self.options.count_optional_chaining && optional {
            self.bump();
        }
    }

    pub(super) fn next_anonymous_name(&mut self, kind: &'static str) -> String {
        self.anon_namer.next(&self.scope_stack, kind)
    }

    pub(super) fn scoped_name(&self, local: &str) -> String {
        if self.scope_stack.is_empty() {
            local.to_string()
        } else {
            format!("{}::{local}", self.scope_stack.join("::"))
        }
    }

    pub(super) fn enter_scoped(
        &mut self,
        local: String,
        start: u32,
        end: u32,
        walk_body: impl FnOnce(&mut Self),
    ) {
        let name = self.scoped_name(&local);
        let start_line = self.lines.line_of(start);
        let end_line = self.lines.end_line_of(start, end);
        self.stack.push(Frame {
            name,
            start_line,
            end_line,
            complexity: 1,
        });
        self.scope_stack.push(local);
        walk_body(self);
        self.scope_stack.pop();
        let frame = self.stack.pop().expect("balanced complexity frame");
        self.finished.push((
            FunctionComplexity {
                file: self.file.to_string(),
                name: frame.name,
                alternate_lines: [None; 2],
                start_line: frame.start_line,
                end_line: frame.end_line,
                complexity: frame.complexity,
            },
            (start, end),
        ));
    }

    pub(super) fn with_isolated_frame(&mut self, walk_body: impl FnOnce(&mut Self)) {
        let saved = std::mem::take(&mut self.stack);
        walk_body(self);
        self.stack = saved;
    }

    pub(super) fn walk_named_expression(&mut self, name: Option<String>, expr: &Expression<'_>) {
        if is_anonymous_callable(expr) || is_anonymous_class(expr) {
            self.pending_name = name;
            walk::walk_expression(self, expr);
            self.pending_name = None;
        } else if let Some(scope) = name {
            self.scope_stack.push(scope);
            walk::walk_expression(self, expr);
            self.scope_stack.pop();
        } else {
            walk::walk_expression(self, expr);
        }
    }

    fn walk_method(
        &mut self,
        it: &oxc_ast::ast::MethodDefinition<'_>,
        body: &oxc_ast::ast::FunctionBody<'_>,
    ) {
        let local = property_key_name(&it.key, self.source).unwrap_or_else(|| "method".to_string());
        let start = if it.decorators.is_empty() {
            it.span.start
        } else {
            it.key.span().start
        };
        self.enter_scoped(local, start, it.span.end, |this| {
            walk::walk_formal_parameters(this, &it.value.params);
            walk::walk_function_body(this, body);
        });
        self.record_decorator(&it.decorators, None);
    }

    // The callable finishes after its nested functions.
    fn record_decorator(&mut self, decorators: &[Decorator<'_>], field: Option<u32>) {
        if let (Some(first), Some((function, _))) = (decorators.first(), self.finished.last_mut()) {
            function.alternate_lines = [Some(self.lines.line_of(first.span.start)), field];
        }
    }

    pub(super) fn walk_class_field<'a>(
        &mut self,
        decorators: &[Decorator<'a>],
        key: &PropertyKey<'a>,
        value: Option<&Expression<'a>>,
        is_static: bool,
    ) {
        for decorator in decorators {
            walk::walk_decorator(self, decorator);
        }
        walk::walk_property_key(self, key);
        let Some(value) = value else {
            return;
        };
        let key_name = property_key_name(key, self.source);
        if is_static {
            self.walk_named_expression(key_name, value);
        } else {
            self.with_isolated_frame(|this| this.walk_named_expression(key_name, value));
        }
        if matches!(
            naming::unwrap_function_expr(value),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        ) {
            self.record_decorator(decorators, Some(self.lines.line_of(key.span().start)));
        }
    }
}

/// Collects per-function McCabe cyclomatic complexity from a prepared `oxc` AST.
pub fn collect_ts_complexity(
    program: &Program<'_>,
    source: &str,
    file: &str,
    options: ComplexityOptions,
) -> Vec<FunctionComplexity> {
    let mut collector = TsComplexityCollector {
        file,
        source,
        lines: LineIndex::new(source),
        options,
        scope_stack: Vec::new(),
        anon_namer: AnonymousNamer::default(),
        pending_name: None,
        stack: Vec::new(),
        finished: Vec::new(),
    };
    collector.visit_program(program);
    collector.finished.sort_by(|(a, _), (b, _)| {
        (a.start_line, a.end_line, &a.name).cmp(&(b.start_line, b.end_line, &b.name))
    });
    disambiguate_duplicate_names(&mut collector.finished, |&(start, end)| {
        callable_fingerprint(&source[start as usize..end as usize])
    });
    collector
        .finished
        .into_iter()
        .map(|(function, _)| function)
        .collect()
}
