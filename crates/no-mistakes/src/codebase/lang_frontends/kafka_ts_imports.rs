use super::kafka_ts_packages::{
    classify_source, has_relevant_require, is_non_kafka_package, require_source,
};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclaration,
};
use oxc_semantic::SymbolId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportedKind {
    KafkaClient,
    NestMicroservicesNs,
    ClientProxyFactory,
    Transport,
    ClientProxy,
    KafkaPackageNs,
    NonKafka,
    UnknownImport,
}

pub(super) fn program_may_have_kafka_or_unknown_import(program: &Program<'_>) -> bool {
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                if !is_non_kafka_package(js_literal(&import.source).as_ref()) {
                    return true;
                }
            }
            Statement::VariableDeclaration(decl) if has_relevant_require(decl) => return true,
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    if has_relevant_require(decl) {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

pub(super) fn collect_imports(program: &Program<'_>) -> FxHashMap<SymbolId, ImportedKind> {
    let mut kinds = FxHashMap::default();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                let source = js_literal(&import.source);
                record_es_import(
                    source.as_ref(),
                    import.specifiers.as_deref().map(|v| v.as_slice()),
                    &mut kinds,
                );
            }
            Statement::VariableDeclaration(decl) => record_cjs_requires(decl, &mut kinds),
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    record_cjs_requires(decl, &mut kinds);
                }
            }
            _ => {}
        }
    }
    kinds
}

fn record_es_import(
    source: &str,
    specifiers: Option<&[ImportDeclarationSpecifier<'_>]>,
    kinds: &mut FxHashMap<SymbolId, ImportedKind>,
) {
    let (nest, kafka, non_kafka) = classify_source(source);
    for specifier in specifiers.into_iter().flatten() {
        match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                let imported = module_export_name(&spec.imported);
                if let Some(sym) = spec.local.symbol_id.get() {
                    kinds.insert(sym, named_kind(imported.as_ref(), nest, kafka, non_kafka));
                }
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                if let Some(sym) = spec.local.symbol_id.get() {
                    kinds.insert(sym, namespace_kind(nest, kafka, non_kafka));
                }
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                if let Some(sym) = spec.local.symbol_id.get() {
                    let kind = if kafka {
                        ImportedKind::KafkaPackageNs
                    } else if non_kafka {
                        ImportedKind::NonKafka
                    } else {
                        ImportedKind::UnknownImport
                    };
                    kinds.insert(sym, kind);
                }
            }
        }
    }
}

fn record_cjs_requires(
    decl: &VariableDeclaration<'_>,
    kinds: &mut FxHashMap<SymbolId, ImportedKind>,
) {
    for declarator in &decl.declarations {
        let Some(source) = declarator
            .init
            .as_ref()
            .map(unwrap_ts_wrappers)
            .and_then(require_source)
        else {
            continue;
        };
        let (nest, kafka, non_kafka) = classify_source(source.as_ref());
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                if let Some(sym) = id.symbol_id.get() {
                    kinds.insert(sym, namespace_kind(nest, kafka, non_kafka));
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    let Some(imported) = static_property_key_name(&prop.key) else {
                        continue;
                    };
                    if let Some(sym) = prop
                        .value
                        .get_binding_identifier()
                        .and_then(|id| id.symbol_id.get())
                    {
                        kinds.insert(sym, named_kind(imported.as_ref(), nest, kafka, non_kafka));
                    }
                }
            }
            _ => {}
        }
    }
}

fn namespace_kind(nest: bool, kafka: bool, non_kafka: bool) -> ImportedKind {
    if nest {
        ImportedKind::NestMicroservicesNs
    } else if kafka {
        ImportedKind::KafkaPackageNs
    } else if non_kafka {
        ImportedKind::NonKafka
    } else {
        ImportedKind::UnknownImport
    }
}

fn named_kind(name: &str, nest: bool, kafka: bool, non_kafka: bool) -> ImportedKind {
    if nest {
        return match name {
            "ClientKafka" | "ClientKafkaProxy" => ImportedKind::KafkaClient,
            "ClientProxyFactory" => ImportedKind::ClientProxyFactory,
            "Transport" => ImportedKind::Transport,
            "ClientProxy" => ImportedKind::ClientProxy,
            _ => ImportedKind::NonKafka,
        };
    }
    if kafka {
        ImportedKind::KafkaClient
    } else if non_kafka {
        ImportedKind::NonKafka
    } else {
        ImportedKind::UnknownImport
    }
}

pub(super) fn is_nest_kafka_client_name(name: &str) -> bool {
    matches!(name, "ClientKafka" | "ClientKafkaProxy")
}
