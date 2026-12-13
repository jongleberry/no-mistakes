//! Body-independent enclosing declaration spans collected during the shared `oxc` pass.

#[path = "declarations_naming.rs"]
mod naming;

use naming::{is_anonymous_callable_or_class, property_key_name};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Class, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, Expression, Function, FunctionBody, MethodDefinition,
    MethodDefinitionKind, ObjectMethodKind, ObjectMethodProperty, ObjectProperty, Program,
    PropertyDefinition, PropertyKey, TSNamespaceDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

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
        pending_name: None,
        spans: Vec::new(),
    };
    collector.visit_program(program);
    collector.spans
}

struct Collector<'s> {
    source: &'s str,
    line_starts: Vec<usize>,
    scope: Vec<String>,
    pending_name: Option<String>,
    spans: Vec<TsDeclarationSpan>,
}

impl Collector<'_> {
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

    fn walk_named<'a>(&mut self, name: Option<String>, expr: &Expression<'a>) {
        if is_anonymous_callable_or_class(expr) {
            self.pending_name = name;
            walk::walk_expression(self, expr);
            self.pending_name = None;
        } else {
            self.with_scope(name, |this| walk::walk_expression(this, expr));
        }
    }

    fn member<'a>(
        &mut self,
        kind: Option<&str>,
        key: &PropertyKey<'a>,
        span: (u32, u32),
        body: &FunctionBody<'a>,
    ) {
        let name = property_key_name(key, self.source).unwrap_or_else(|| "method".to_owned());
        let local = kind.map_or(name.clone(), |prefix| format!("{prefix} {name}"));
        self.record(local, span.0, span.1, |this| walk::walk_function_body(this, body));
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        let anonymous = match &it.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.is_none(),
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => func.id.is_none(),
            decl => decl.as_expression().is_some_and(is_anonymous_callable_or_class),
        };
        if anonymous {
            self.pending_name = Some("default".to_owned());
            walk::walk_export_default_declaration(self, it);
            self.pending_name = None;
        } else {
            walk::walk_export_default_declaration(self, it);
        }
    }

    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.with_scope(Some(it.id.name.as_str().to_owned()), |this| {
            walk::walk_ts_namespace_declaration(this, it);
        });
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        let name = it.id.as_ref().map(|id| id.name.as_str().to_owned()).or_else(|| self.pending_name.take());
        // Anonymous classes cannot supply a stable lexical scope; skip recording their members so they cannot collide with enclosing declarations.
        if name.is_some() {
            self.with_scope(name, |this| walk::walk_class(this, it));
        }
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        walk::walk_binding_pattern(self, &it.id);
        let Some(init) = it.init.as_ref() else { return };
        let name = match &it.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str().to_owned()),
            _ => None,
        };
        self.walk_named(name, init);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        walk::walk_property_key(self, &it.key);
        self.walk_named(property_key_name(&it.key, self.source), &it.value);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        walk::walk_property_key(self, &it.key);
        if let Some(value) = it.value.as_ref() {
            self.walk_named(property_key_name(&it.key, self.source), value);
        }
    }

    fn visit_object_method_property(&mut self, it: &ObjectMethodProperty<'a>) {
        if let Some(body) = it.value.body.as_ref() {
            let kind = match it.kind { ObjectMethodKind::Get => Some("get"), ObjectMethodKind::Set => Some("set"), _ => None };
            self.member(kind, &it.key, (it.span.start, it.span.end), body);
        }
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        if let Some(body) = it.value.body.as_ref() {
            let kind = match it.kind { MethodDefinitionKind::Get => Some("get"), MethodDefinitionKind::Set => Some("set"), _ => None };
            self.member(kind, &it.key, (it.key.span().start, it.span.end), body);
        }
    }

    fn visit_function(&mut self, it: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        let Some(body) = it.body.as_ref() else { return };
        let local = it.id.as_ref().map(|id| id.name.as_str().to_owned()).or_else(|| self.pending_name.take());
        match local {
            Some(local) => self.record(local, it.span.start, it.span.end, |this| walk::walk_function_body(this, body)),
            None => walk::walk_function_body(self, body),
        }
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        match self.pending_name.take() {
            Some(local) => self.record(local, it.span.start, it.span.end, |this| walk::walk_arrow_function_expression(this, it)),
            None => walk::walk_arrow_function_expression(self, it),
        }
    }
}

#[cfg(test)]
#[path = "declarations_tests.rs"]
mod tests;
