//! Capture dispatch per local callable during the existing AST traversal.
//! The export resolver chooses the binding only after all modules are known.
use super::QueueVisitor;
use crate::extract_helpers::{binding_name, export_name};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, Program, Statement,
    VariableDeclarationKind,
};
use oxc_span::GetSpan;

#[derive(Clone, Debug, Default)]
pub(crate) struct Dispatch {
    pub jobs: Vec<String>,
    pub imports: Vec<String>,
    pub uncertain: bool,
    pub fallback: bool,
}

pub(crate) fn index(program: &Program<'_>) -> FxHashMap<u32, String> {
    // An export list may precede or follow its declaration. Private helpers
    // that are not registered workers must keep their original job scope.
    let mut aliases = std::collections::HashSet::new();
    for stmt in &program.body {
        match stmt {
            Statement::ExportNamedDeclaration(list) if !list.export_kind.is_type() => {
                aliases.extend(
                    list.specifiers
                        .iter()
                        .filter(|s| !s.export_kind.is_type())
                        .map(|s| export_name(&s.local)),
                );
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(Expression::Identifier(id)) = export
                    .declaration
                    .as_expression()
                    .map(Expression::get_inner_expression)
                {
                    aliases.insert(id.name.to_string());
                }
            }
            _ => {}
        }
    }
    let mut names = FxHashMap::default();
    for stmt in &program.body {
        let declaration = match stmt {
            Statement::ExportDefaultDeclaration(export) => {
                let kind = &export.declaration;
                if let ExportDefaultDeclarationKind::FunctionDeclaration(func) = kind {
                    names.insert(func.span.start, "default".into());
                } else if let Some(expr) =
                    kind.as_expression().map(Expression::get_inner_expression)
                {
                    if expr.is_function() {
                        names.insert(expr.span().start, "default".into());
                    }
                }
                continue;
            }
            Statement::ExportDeclaration(export) => &export.declaration,
            _ => {
                let Some(decl) = stmt.as_declaration() else {
                    continue;
                };
                decl
            }
        };
        let exported =
            |name: &str| matches!(stmt, Statement::ExportDeclaration(_)) || aliases.contains(name);
        match declaration {
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = func.id.as_ref().filter(|id| exported(id.name.as_str())) {
                    names.insert(func.span.start, id.name.to_string());
                }
            }
            Declaration::VariableDeclaration(vars)
                if vars.kind == VariableDeclarationKind::Const =>
            {
                for var in &vars.declarations {
                    if let (Some(name), Some(init)) = (
                        binding_name(&var.id),
                        var.init.as_ref().map(Expression::get_inner_expression),
                    ) {
                        if init.is_function() && exported(&name) {
                            names.insert(init.span().start, name);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    names
}

pub(crate) fn record<'a>(visitor: &mut QueueVisitor<'a>, body: &oxc_ast::ast::FunctionBody<'a>) {
    capture(visitor, |visitor| {
        oxc_ast_visit::walk::walk_function_body(visitor, body);
        super::fallback::processes_other_names(visitor, body)
    });
}

pub(crate) fn capture<'a>(
    visitor: &mut QueueVisitor<'a>,
    walk: impl FnOnce(&mut QueueVisitor<'a>) -> bool,
) {
    let binding = visitor
        .function_stack
        .last()
        .and_then(|start| visitor.processor_consts.callables.get(start))
        .cloned();
    let jobs = visitor.facts.referenced_jobs.len();
    let imports = visitor.facts.referenced_job_imports.len();
    let dynamic = std::mem::take(&mut visitor.facts.referenced_jobs_dynamic);
    let fallback = walk(visitor);
    if fallback && visitor.active_processor == visitor.function_stack.last().copied() {
        visitor.workers.note_fallback();
    }
    if let Some(binding) = binding {
        let dispatch = Dispatch {
            jobs: visitor.facts.referenced_jobs[jobs..].to_vec(),
            imports: visitor.facts.referenced_job_imports[imports..].to_vec(),
            uncertain: visitor.facts.referenced_jobs_dynamic || visitor.job_frames.is_empty(),
            fallback,
        };
        visitor.facts.dispatch.insert(binding, dispatch);
    }
    visitor.facts.referenced_jobs_dynamic |= dynamic;
}
