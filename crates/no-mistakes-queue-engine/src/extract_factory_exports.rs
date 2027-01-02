use crate::extract_helpers::{binding_name, export_name, static_string};
use crate::extract_model::FileData;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    Declaration, ExportAllDeclaration, ExportDeclaration, ExportFromDeclaration,
    ExportNamedDeclaration, Expression, VariableDeclarationKind,
};

pub(crate) fn note_export(visitor: &mut QueueVisitor<'_>, decl: &ExportNamedDeclaration<'_>) {
    if decl.export_kind.is_type() {
        return;
    }
    for spec in &decl.specifiers {
        if spec.export_kind.is_type() {
            continue;
        }
        let local = export_name(&spec.local);
        let exported = export_name(&spec.exported);
        if visitor.facts.queue_bindings.contains_key(&local) {
            if let Some(queue_name) = visitor.facts.queue_bindings.get(&local).cloned() {
                visitor
                    .facts
                    .queue_exports
                    .insert(exported.clone(), queue_name);
            }
            visitor.facts.reexports.push((exported, local));
            continue;
        }
        visitor.facts.reexports.push((exported, local));
    }
}

/// `export { local }` can appear before `const local = new Queue(...)`.
pub(crate) fn publish_reexported_queues(facts: &mut FileData, program: &oxc_ast::ast::Program<'_>) {
    for (exported, local) in &facts.reexports {
        if facts.export_from.contains_key(exported) {
            continue;
        }
        if let Some(source) = facts.namespace_imports.get(local) {
            facts
                .forwarding
                .namespace_exports
                .insert(exported.clone(), source.clone());
        }
    }
    if facts.reexports.is_empty() && facts.default_export_alias.is_none() {
        return;
    }
    // Inspect only module declarations. The visitor's spelling map includes
    // nested scopes and would also miss declarations after the export list.
    for statement in &program.body {
        let oxc_ast::ast::Statement::VariableDeclaration(vars) = statement else {
            continue;
        };
        if vars.kind != VariableDeclarationKind::Const {
            continue;
        }
        for decl in &vars.declarations {
            if let (Some(name), Some(value)) = (
                binding_name(&decl.id),
                decl.init
                    .as_ref()
                    .map(Expression::get_inner_expression)
                    .and_then(static_string),
            ) {
                facts.named_job_strings.insert(name, value);
            }
        }
    }
    let copied = facts
        .reexports
        .iter()
        .filter(|(exported, _)| !facts.export_from.contains_key(exported))
        .filter_map(|(exported, local)| {
            facts
                .queue_bindings
                .get(local)
                .map(|queue_name| (exported.clone(), queue_name.clone()))
        })
        .collect::<Vec<_>>();
    for (exported, queue_name) in copied {
        facts.queue_exports.insert(exported, queue_name);
    }
}

pub(crate) fn note_export_from(visitor: &mut QueueVisitor<'_>, decl: &ExportFromDeclaration<'_>) {
    if decl.export_kind.is_type() {
        return;
    }
    let specifier = no_mistakes_ts_facts::ast::js_literal(&decl.source);
    for spec in &decl.specifiers {
        if spec.export_kind.is_type() {
            continue;
        }
        let imported = export_name(&spec.local);
        let exported = export_name(&spec.exported);
        // The exported name is not a local binding. Lookup follows it through `specifier`.
        visitor
            .facts
            .export_from
            .insert(exported.clone(), (specifier.to_string(), imported));
        visitor.facts.reexports.push((exported.clone(), exported));
    }
}

pub(crate) fn note_export_all(visitor: &mut QueueVisitor<'_>, decl: &ExportAllDeclaration<'_>) {
    if decl.export_kind.is_type() {
        return;
    }
    let source = no_mistakes_ts_facts::ast::js_literal(&decl.source).into_owned();
    if let Some(name) = &decl.exported {
        // A namespace exposes the module without re-exporting its individual names.
        visitor
            .facts
            .forwarding
            .namespace_exports
            .insert(export_name(name), source.clone());
        visitor.facts.forwarding.namespace_sources.push(source);
    } else {
        visitor.facts.star_exports.push(source);
    }
}

pub(crate) fn note_exported_declaration(
    visitor: &mut QueueVisitor<'_>,
    decl: &ExportDeclaration<'_>,
) {
    match &decl.declaration {
        Declaration::VariableDeclaration(var_decl) => {
            for declarator in &var_decl.declarations {
                let Some(name) = binding_name(&declarator.id) else {
                    for id in declarator.id.get_binding_identifiers() {
                        visitor.facts.exported_values.insert(id.name.to_string());
                    }
                    continue;
                };
                visitor.facts.exported_values.insert(name.clone());
                if matches!(
                    var_decl.kind,
                    VariableDeclarationKind::Let | VariableDeclarationKind::Var
                ) {
                    visitor.facts.mutable_exported_strings.insert(name.clone());
                }
                if let Some(Expression::Identifier(id)) = declarator
                    .init
                    .as_ref()
                    .map(Expression::get_inner_expression)
                {
                    visitor
                        .facts
                        .exported_initializers
                        .insert(name.clone(), id.name.to_string());
                }
                if var_decl.kind == VariableDeclarationKind::Const {
                    if let Some(value) = declarator
                        .init
                        .as_ref()
                        .and_then(|expr| static_string(expr.get_inner_expression()))
                    {
                        visitor.facts.named_job_strings.insert(name.clone(), value);
                    }
                }
                if let Some(value) = declarator.init.as_ref().and_then(static_string) {
                    visitor.facts.exported_strings.insert(name, value);
                }
            }
        }
        Declaration::FunctionDeclaration(function) => {
            if let Some(id) = &function.id {
                visitor.facts.exported_values.insert(id.name.to_string());
            }
        }
        Declaration::ClassDeclaration(class) => {
            if let Some(id) = &class.id {
                visitor.facts.exported_values.insert(id.name.to_string());
            }
        }
        _ => {}
    }
}
