use oxc_ast::{ast::Program, AstKind};
use oxc_semantic::SemanticBuilder;
use oxc_span::GetSpan;

pub mod arguments;
mod importer_precision;
mod legacy_references;
mod manual;
pub use manual::{ManualForward, ManualMock, ModuleMockCall};
mod modules;
pub(crate) use modules::qualifier_root;
pub use modules::type_selection::picked_call_export;
mod node_loaders;
mod reads;
mod receiver_safety;
mod separate;
mod static_dynamic;
pub use node_loaders::NodeLoaderCall;
pub use reads::{may_load_module, module_reads, ModuleRead};
pub use static_dynamic::FoldedImport;
mod source;
pub use source::*;
mod types;
pub use types::*;

pub fn extract_with_arguments(program: &Program<'_>, collect: bool) -> TypeScriptModuleFacts {
    extract_program(program, collect, false)
}

pub fn extract_program(
    program: &Program<'_>,
    collect: bool,
    source: bool,
) -> TypeScriptModuleFacts {
    let built = SemanticBuilder::new()
        .with_build_nodes(true)
        .with_check_syntax_error(true)
        .build(program);
    extract_selected(&built.semantic, &built.diagnostics, collect, source)
}

pub fn extract_from_semantic(
    semantic: &oxc_semantic::Semantic<'_>,
    diagnostics: &[oxc_diagnostics::OxcDiagnostic],
    collect: bool,
) -> TypeScriptModuleFacts {
    extract_selected(semantic, diagnostics, collect, false)
}

pub fn extract_selected(
    semantic: &oxc_semantic::Semantic<'_>,
    diagnostics: &[oxc_diagnostics::OxcDiagnostic],
    collect: bool,
    source: bool,
) -> TypeScriptModuleFacts {
    let scoping = semantic.scoping();
    let mut facts = TypeScriptModuleFacts {
        source_facts: source.then(Box::default),
        ..Default::default()
    };
    let mut legacy_references = legacy_references::collect(semantic);
    for diagnostic in diagnostics {
        facts.diagnostics.push(ModuleDiagnostic {
            kind: "semanticError".into(),
            message: diagnostic.to_string(),
            span: None,
        });
    }
    let mut type_imports = Vec::new();
    for id in scoping.symbol_ids() {
        let scope = scoping.symbol_scope_id(id);
        let name = scoping.symbol_name(id);
        let flags = scoping.symbol_flags(id);
        let origins = separate::origins(semantic, id);
        if origins.is_none() && !scoping.symbol_redeclarations(id).is_empty() {
            if importer_precision::importer_safe(semantic, id) {
                let span = scoping.symbol_span(id);
                facts.importer_safe.push((span.start, span.end));
            }
            facts.diagnostics.push(ModuleDiagnostic {
                kind: "unsupported".into(),
                message: "Merged binding declarations are unsupported".into(),
                span: Some(scoping.symbol_span(id).into()),
            });
        }
        let shadows = scoping
            .scope_parent_id(scope)
            .and_then(|parent| scoping.find_binding(parent, scoping.symbol_ident(id)))
            .map(|parent| parent.index());
        let mut types = Vec::new();
        let mut references = scoping
            .get_resolved_references(id)
            .filter_map(|reference| {
                let flags = reference.flags();
                // `typeof Value` is a type query, not a runtime evaluation.
                let usage = BindingReference {
                    span: semantic.nodes().kind(reference.node_id()).span().into(),
                    runtime: flags.is_value() && !flags.is_value_as_type(),
                    read: flags.is_read(),
                    type_query: flags.is_value_as_type()
                        || (flags.is_type()
                            && separate::in_type_query(semantic, reference.node_id())),
                    type_only: flags.is_type() || flags.is_value_as_type(),
                };
                if origins.is_some() && usage.type_only && !usage.type_query {
                    types.push(usage);
                    None
                } else {
                    Some(usage)
                }
            })
            .collect();
        if let Some(extra) = legacy_references.remove(&id) {
            legacy_references::merge(semantic, id, &mut references, extra);
        }
        // Keep catch parameters in the body scope in the legacy module-facts report.
        let reported_scope = if scoping.scope_flags(scope).is_catch_clause() {
            match semantic.nodes().kind(scoping.get_node_id(scope)) {
                AstKind::CatchClause(clause) => clause.body.scope_id.get().unwrap_or(scope),
                _ => scope,
            }
        } else {
            scope
        };
        let mut binding = ModuleBinding {
            id: id.index(),
            name: name.into(),
            scope_id: reported_scope.index(),
            span: scoping.symbol_span(id).into(),
            imported: flags.is_import(),
            runtime: (flags.is_value() || (flags.is_import() && !flags.is_type_import()))
                && !flags.is_ambient(),
            type_only: !flags.is_value() && (!flags.is_import() || flags.is_type_import()),
            shadows,
            references,
        };
        if let Some((import, value)) = origins {
            type_imports.push(separate::split(&mut binding, import, value, types));
        }
        facts.bindings.push(binding);
    }
    facts.scopes = scoping
        .scope_descendants_from_root()
        .map(|id| ModuleScope {
            id: id.index(),
            parent_id: scoping.scope_parent_id(id).map(|parent| parent.index()),
        })
        .collect();
    modules::collect(semantic, &mut facts, collect);
    separate::attach(&mut facts, type_imports);
    receiver_safety::collect(semantic, &mut facts);
    facts.transparent_receiver_writes =
        std::sync::Arc::new(arguments::transparent_receiver_writes(semantic));
    if collect && facts.diagnostics.iter().all(argument_safe_diagnostic) {
        modules::collect_require_bindings(semantic, &mut facts);
        crate::hooks::record_work("facts.call_arguments.collections", 1);
        let (call_arguments, provenance) = arguments::collect(semantic, &facts);
        facts.call_arguments = Some(std::sync::Arc::new(call_arguments));
        facts.path_provenance = Some(std::sync::Arc::new(provenance));
    }
    facts
}

pub fn argument_safe_diagnostic(diagnostic: &ModuleDiagnostic) -> bool {
    diagnostic.kind == "unsupported"
        && matches!(
            diagnostic.message.as_str(),
            "Non-literal dynamic import specifier"
                | "Shadowed require is not a module loader"
                | "Non-literal or unsupported require specifier"
                | "Indirect require reference is unsupported"
        )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod argument_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod argument_glob_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod argument_glob_match_base_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod argument_glob_match_base_option_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod instance_property_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod argument_matrix_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod path_provenance_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod mock_boundary_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod provenance_behavior_boundary_tests;
