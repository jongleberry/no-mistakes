use super::const_values::{record_const, record_unknown, ConstScopes};
use super::patterns::{banned_segment_config, single_binding_name};
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;
use std::collections::HashMap;

pub(super) struct TopLevelBindings {
    pub(super) next_config: HashMap<String, Vec<(u32, String)>>,
    pub(super) segment_config: HashMap<String, String>,
    pub(super) local_fetch: bool,
    pub(super) static_consts: ConstScopes,
    pub(super) mutated_objects: FxHashSet<u32>,
}

pub(super) fn top_level_bindings(
    program: &Program<'_>,
    segment_config: bool,
    semantic: super::mutations::SemanticFacts,
) -> TopLevelBindings {
    let mut bindings = TopLevelBindings {
        next_config: HashMap::new(),
        segment_config: HashMap::new(),
        local_fetch: false,
        static_consts: ConstScopes::with_root(semantic.bound_undefined_spans),
        mutated_objects: semantic.mutated_objects,
    };
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                let specs = import.specifiers.as_deref().map(|v| &**v);
                bindings.local_fetch |= imports_fetch(specs);
                if let Some(specs) = specs {
                    for spec in specs {
                        record_unknown(&mut bindings.static_consts, spec.local().name.as_str());
                    }
                }
            }
            Statement::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    record_unknown(&mut bindings.static_consts, id.name.as_str());
                }
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    record_unknown(&mut bindings.static_consts, id.name.as_str());
                }
            }
            Statement::VariableDeclaration(var) => {
                collect_top_level_var(var, &mut bindings, segment_config);
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(var) => {
                    collect_top_level_var(var, &mut bindings, segment_config);
                }
                Declaration::FunctionDeclaration(function) => {
                    if let Some(id) = &function.id {
                        record_unknown(&mut bindings.static_consts, id.name.as_str());
                    }
                }
                Declaration::ClassDeclaration(class) => {
                    if let Some(id) = &class.id {
                        record_unknown(&mut bindings.static_consts, id.name.as_str());
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    bindings
}

fn imports_fetch(specifiers: Option<&[ImportDeclarationSpecifier<'_>]>) -> bool {
    specifiers.is_some_and(|specifiers| {
        specifiers.iter().any(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                spec.local.name.as_str() == "fetch"
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                spec.local.name.as_str() == "fetch"
            }
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                spec.local.name.as_str() == "fetch"
            }
        })
    })
}

fn collect_top_level_var(
    var: &VariableDeclaration<'_>,
    bindings: &mut TopLevelBindings,
    segment_config: bool,
) {
    for decl in &var.declarations {
        let Some(name) = single_binding_name(&decl.id) else {
            record_pattern_unknown(&mut bindings.static_consts, &decl.id);
            continue;
        };
        if name == "fetch" {
            bindings.local_fetch = true;
        }
        let Some(init) = decl.init.as_ref() else {
            record_unknown(&mut bindings.static_consts, &name);
            continue;
        };
        if var.kind == VariableDeclarationKind::Const {
            let is_mutated = bindings.mutated_objects.contains(&decl.id.span().start);
            record_const(&mut bindings.static_consts, &name, init, is_mutated);
        } else {
            record_unknown(&mut bindings.static_consts, &name);
        }
        let config_findings = super::config::expression_findings(init, &bindings.static_consts);
        if !config_findings.is_empty() {
            bindings.next_config.insert(name.clone(), config_findings);
        }
        if segment_config && banned_segment_config(name.as_str(), init, &bindings.static_consts) {
            bindings
                .segment_config
                .insert(name.clone(), segment_config_message(&name));
        }
    }
}

fn record_pattern_unknown(scopes: &mut ConstScopes, pattern: &BindingPattern<'_>) {
    for id in pattern.get_binding_identifiers() {
        record_unknown(scopes, id.name.as_str());
    }
}

fn segment_config_message(name: &str) -> String {
    format!("Next.js `{name}` cache segment config is disabled; remove static caching")
}
