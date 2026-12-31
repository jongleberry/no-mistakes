//! Capture dispatch per local callable during the existing AST traversal.
//! The export resolver chooses the binding only after all modules are known.
use super::QueueVisitor;
use crate::extract_helpers::{binding_name, export_name};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::BindingIdentifier;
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

#[path = "extract_processor_commonjs.rs"]
mod commonjs;
pub(crate) use commonjs::CommonJs;

fn reassigned(visitor: &QueueVisitor<'_>, id: &BindingIdentifier<'_>) -> bool {
    visitor
        .scoping
        .zip(id.symbol_id.get())
        .is_some_and(|(scope, symbol)| scope.symbol_is_mutated(symbol))
}

pub(crate) fn index(visitor: &mut QueueVisitor<'_>, program: &Program<'_>) {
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
    visitor.facts.commonjs = commonjs::processor(program, visitor, &mut aliases, &mut names);
    // A named require selects the property directly, without BullMQ's
    // default-module unwrapping. Only accept unambiguous global writes.
    if let Some(scope) = visitor.scoping {
        for (name, value) in no_mistakes_ts_facts::commonjs::exports(program, scope) {
            if matches!(name.as_str(), "*" | "default") {
                continue;
            }
            if value.is_function() {
                visitor.facts.exported_values.insert(name.clone());
                names.insert(value.span().start, name);
            } else if let Expression::Identifier(id) = value {
                aliases.insert(id.name.to_string());
            }
        }
    }
    for stmt in &program.body {
        let declaration = match stmt {
            Statement::ExportDefaultDeclaration(export) => {
                let kind = &export.declaration;
                if let ExportDefaultDeclarationKind::FunctionDeclaration(func) = kind {
                    if !func.id.as_ref().is_some_and(|id| reassigned(visitor, id)) {
                        names.insert(func.span.start, "default".into());
                    }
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
                if let Some(id) = func
                    .id
                    .as_ref()
                    .filter(|id| exported(id.name.as_str()) && !reassigned(visitor, id))
                {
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
    visitor.processor_consts.callables = names;
}

pub(crate) fn capture<'a>(
    visitor: &mut QueueVisitor<'a>,
    walk: impl FnOnce(&mut QueueVisitor<'a>),
) {
    let Some(binding) = visitor
        .function_stack
        .last()
        .and_then(|start| visitor.processor_consts.callables.get(start))
        .cloned()
    else {
        walk(visitor);
        return;
    };
    // Isolate this callable before the file-wide summary merges sibling exports.
    let jobs = visitor.facts.referenced_jobs.len();
    let imports = visitor.facts.referenced_job_imports.len();
    let dynamic = std::mem::take(&mut visitor.facts.referenced_jobs_dynamic);
    let fallback = std::mem::take(&mut visitor.facts.processes_other_names);
    walk(visitor);
    let facts = &mut visitor.facts;
    facts.dispatch.insert(
        binding,
        Dispatch {
            jobs: facts.referenced_jobs[jobs..].to_vec(),
            imports: facts.referenced_job_imports[imports..].to_vec(),
            uncertain: facts.referenced_jobs_dynamic,
            fallback: facts.processes_other_names,
        },
    );
    facts.referenced_jobs_dynamic |= dynamic;
    facts.processes_other_names |= fallback;
}
