use crate::extract_helpers::{binding_name, export_name, static_string};
use crate::extract_model::FileData;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    Declaration, ExportAllDeclaration, ExportDeclaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportFromDeclaration, ExportNamedDeclaration, Expression,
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
pub(crate) fn publish_reexported_queues(facts: &mut FileData) {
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
    // `export type *` and `export * as ns` do not re-export value names.
    if decl.export_kind.is_type() || decl.exported.is_some() {
        return;
    }
    visitor
        .facts
        .star_exports
        .push(no_mistakes_ts_facts::ast::js_literal(&decl.source).into_owned());
}

pub(crate) fn note_exported_declaration(
    visitor: &mut QueueVisitor<'_>,
    decl: &ExportDeclaration<'_>,
) {
    match &decl.declaration {
        Declaration::VariableDeclaration(var_decl) => {
            for declarator in &var_decl.declarations {
                let Some(name) = binding_name(&declarator.id) else {
                    continue;
                };
                visitor.facts.exported_values.insert(name.clone());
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

pub(crate) fn note_export_default<'a>(
    visitor: &mut QueueVisitor<'a>,
    decl: &ExportDefaultDeclaration<'a>,
) {
    match &decl.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
            // Outside an inline processor, job_frame only follows a parameter
            // named job. Silence about another parameter proves nothing.
            visitor.facts.has_default_function = true;
            visitor.facts.default_function_name = func.id.as_ref().map(|id| id.name.to_string());
            visitor.facts.tracked_default_job =
                func.body
                    .as_ref()
                    .is_some_and(|body| direct_job_reads(body))
                    && func.params.items.first().is_some_and(|param| {
                        binding_name(&param.pattern).as_deref() == Some("job")
                    });
            crate::job_options::note_factory_default_function(visitor, func);
            visitor.facts.exported_values.insert("default".to_string());
        }
        ExportDefaultDeclarationKind::ClassDeclaration(_) => {
            visitor.facts.exported_values.insert("default".to_string());
        }
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => {}
        kind => {
            if let Some(expr) = kind.as_expression() {
                if let Expression::Identifier(id) = expr.get_inner_expression() {
                    visitor.facts.default_export_alias = Some(id.name.to_string());
                } else {
                    visitor.note_default_queue(expr.get_inner_expression());
                    visitor.facts.exported_values.insert("default".to_string());
                }
            }
        }
    }
}

// A bare job can be aliased, destructured or passed to a dispatcher.
// Only direct property reads leave the name analysis complete.
fn direct_job_reads(body: &oxc_ast::ast::FunctionBody<'_>) -> bool {
    use oxc_ast::ast::{IdentifierReference, StaticMemberExpression};
    use oxc_ast_visit::{walk, Visit};
    struct Reads(bool);
    impl<'a> Visit<'a> for Reads {
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            if id.name == "job" {
                self.0 = false;
            }
        }
        fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
            if !member.object.is_specific_id("job") {
                walk::walk_static_member_expression(self, member);
            }
        }
    }
    let mut reads = Reads(true);
    reads.visit_function_body(body);
    reads.0
}
