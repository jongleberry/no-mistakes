use super::ast::is_cache_directive;
use super::bindings::TopLevelBindings;
use super::const_values::{record_const, ConstScopes};
use super::fetch_options::{evaluate_summary, resolve_fetch_options, MAX_UNANALYZABLE_MESSAGE};
use super::patterns::{banned_segment_config, single_binding_name};
use super::NextjsCachingFinding;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{AssignmentExpression, CallExpression, Declaration, Expression, FunctionBody};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;
use std::collections::{HashMap, HashSet};

pub struct NextjsCachingVisitor<'a> {
    pub(super) source: &'a str,
    pub findings: Vec<NextjsCachingFinding>,
    unstable_cache_bindings: HashSet<String>,
    next_cache_namespaces: HashSet<String>,
    next_config_bindings: HashMap<String, Vec<(u32, String)>>,
    segment_config_bindings: HashMap<String, String>,
    local_fetch: bool,
    segment_config: bool,
    next_config: bool,
    pub(super) const_scopes: ConstScopes,
    pub(super) mutated_objects: FxHashSet<u32>,
}

impl<'a> NextjsCachingVisitor<'a> {
    pub(super) fn new(
        source: &'a str,
        findings: Vec<NextjsCachingFinding>,
        bindings: TopLevelBindings,
        segment_config: bool,
        next_config: bool,
    ) -> Self {
        Self {
            source,
            findings,
            unstable_cache_bindings: HashSet::new(),
            next_cache_namespaces: HashSet::new(),
            next_config_bindings: bindings.next_config,
            segment_config_bindings: bindings.segment_config,
            local_fetch: bindings.local_fetch,
            segment_config,
            next_config,
            const_scopes: bindings.static_consts,
            mutated_objects: bindings.mutated_objects,
        }
    }

    pub(super) fn push(&mut self, byte_offset: u32, message: impl Into<String>) {
        self.findings.push(NextjsCachingFinding {
            unanalyzable: false,
            line: byte_offset_to_line(self.source, byte_offset as usize) as usize,
            message: message.into(),
        });
    }
    pub(super) fn push_unanalyzable(&mut self, byte_offset: u32, message: impl Into<String>) {
        self.push(byte_offset, message);
        if let Some(last) = self.findings.last_mut() {
            last.unanalyzable = true;
        }
    }
    pub fn check_fetch_call(&mut self, call: &CallExpression<'a>) {
        if !matches!(&call.callee, Expression::Identifier(callee) if callee.name == "fetch")
            || self.local_fetch
        {
            return;
        }
        let Some(summary) = call
            .arguments
            .get(1)
            .and_then(|arg| resolve_fetch_options(arg, &self.const_scopes))
        else {
            return;
        };
        let eval = evaluate_summary(summary);
        for finding in eval.findings {
            self.push(call.span.start, finding);
        }
        if eval.max_unanalyzable {
            self.push_unanalyzable(call.span.start, MAX_UNANALYZABLE_MESSAGE);
        }
    }

    pub fn check_call(&mut self, call: &CallExpression<'a>) {
        match &call.callee {
            Expression::Identifier(callee)
                if self.unstable_cache_bindings.contains(callee.name.as_str()) =>
            {
                self.push(call.span.start, unstable_cache_message());
            }
            Expression::StaticMemberExpression(member)
                if member.property.name.as_str() == "unstable_cache"
                    && self.is_next_cache_namespace(&member.object) =>
            {
                self.push(call.span.start, unstable_cache_message());
            }
            _ => {}
        }
    }

    pub fn check_import(&mut self, import: &oxc_ast::ast::ImportDeclaration<'a>) {
        let Some(effects) = super::cache_imports::effects(import) else {
            return;
        };
        self.unstable_cache_bindings
            .extend(effects.unstable_cache_bindings);
        self.next_cache_namespaces.extend(effects.namespaces);
        for (start, message) in effects.findings {
            self.push(start, message);
        }
    }

    pub fn check_export(&mut self, export: &oxc_ast::ast::ExportDeclaration<'a>) {
        if !self.segment_config {
            return;
        }
        let Declaration::VariableDeclaration(var_decl) = &export.declaration else {
            return;
        };
        for decl in &var_decl.declarations {
            let Some(name) = single_binding_name(&decl.id) else {
                continue;
            };
            let Some(init) = decl.init.as_ref() else {
                continue;
            };
            if var_decl.kind == oxc_ast::ast::VariableDeclarationKind::Const {
                let mutated = self.mutated_objects.contains(&decl.id.span().start);
                record_const(&mut self.const_scopes, &name, init, mutated);
            }
            if banned_segment_config(name.as_str(), init, &self.const_scopes) {
                self.push(decl.span.start, segment_config_message(&name));
            }
        }
    }

    pub fn check_export_specifiers(&mut self, export: &oxc_ast::ast::ExportNamedDeclaration<'a>) {
        for specifier in &export.specifiers {
            if let Some(message) = self
                .segment_config_bindings
                .get(no_mistakes_ts_facts::ast::module_export_name(&specifier.local).as_ref())
            {
                self.push(specifier.span.start, message.clone());
            }
        }
    }

    pub fn check_default_export(&mut self, export: &oxc_ast::ast::ExportDefaultDeclaration<'a>) {
        if !self.next_config {
            return;
        }
        self.push_next_config_findings(super::config::default_export_findings(
            &export.declaration,
            &self.next_config_bindings,
            &self.const_scopes,
        ));
    }

    pub fn check_assignment(&mut self, assignment: &AssignmentExpression<'a>) {
        if !self.next_config {
            return;
        }
        self.push_next_config_findings(super::config::assignment_findings(
            assignment,
            &self.next_config_bindings,
            &self.const_scopes,
        ));
    }

    fn push_next_config_findings(&mut self, findings: Vec<(u32, String)>) {
        for (start, message) in findings {
            self.push(start, message);
        }
    }

    pub fn check_function_body_directives(&mut self, body: &FunctionBody<'a>) {
        for directive in &body.directives {
            if is_cache_directive(directive.directive.as_str()) {
                self.push(
                    directive.span.start,
                    "Next.js cache directives are disabled; remove this directive",
                );
            }
        }
    }

    fn is_next_cache_namespace(&self, expr: &Expression<'a>) -> bool {
        matches!(expr, Expression::Identifier(id) if self.next_cache_namespaces.contains(id.name.as_str()))
    }
}

fn unstable_cache_message() -> &'static str {
    "Next.js unstable_cache is disabled; compute this value per request"
}

pub(super) fn segment_config_message(name: &str) -> String {
    format!("Next.js `{name}` cache segment config is disabled; remove static caching")
}
