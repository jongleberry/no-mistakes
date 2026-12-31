use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclaration,
};
use oxc_semantic::SymbolId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportedKind {
    KafkaClient,
    NestMicroservicesNs,
    ClientProxyFactory,
    Transport,
    KafkaPackageNs,
}

const KAFKA_PACKAGES: &[&str] = &[
    "kafkajs",
    "kafka-node",
    "node-rdkafka",
    "@confluentinc/kafka-javascript",
    "@platformatic/kafka",
];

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
    let (nest, kafka) = (is_nest_microservices(source), is_kafka_package(source));
    if !nest && !kafka {
        return;
    }
    for specifier in specifiers.into_iter().flatten() {
        match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                let imported = module_export_name(&spec.imported);
                if let (Some(sym), Some(kind)) = (
                    spec.local.symbol_id.get(),
                    named_kind(imported.as_ref(), nest, kafka),
                ) {
                    kinds.insert(sym, kind);
                }
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                if let Some(sym) = spec.local.symbol_id.get() {
                    let kind = if nest {
                        ImportedKind::NestMicroservicesNs
                    } else {
                        ImportedKind::KafkaPackageNs
                    };
                    kinds.insert(sym, kind);
                }
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) if kafka => {
                if let Some(sym) = spec.local.symbol_id.get() {
                    kinds.insert(sym, ImportedKind::KafkaPackageNs);
                }
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {}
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
        let (nest, kafka) = (
            is_nest_microservices(source.as_ref()),
            is_kafka_package(source.as_ref()),
        );
        if !nest && !kafka {
            continue;
        }
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                if let Some(sym) = id.symbol_id.get() {
                    let kind = if nest {
                        ImportedKind::NestMicroservicesNs
                    } else {
                        ImportedKind::KafkaPackageNs
                    };
                    kinds.insert(sym, kind);
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    let Some(imported) = static_property_key_name(&prop.key) else {
                        continue;
                    };
                    if let (Some(sym), Some(kind)) = (
                        prop.value
                            .get_binding_identifier()
                            .and_then(|id| id.symbol_id.get()),
                        named_kind(imported.as_ref(), nest, kafka),
                    ) {
                        kinds.insert(sym, kind);
                    }
                }
            }
            _ => {}
        }
    }
}

fn require_source<'a>(expr: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if callee.name != "require" {
        return None;
    }
    let first = call.arguments.first()?.as_expression()?;
    let Expression::StringLiteral(literal) = unwrap_ts_wrappers(first) else {
        return None;
    };
    Some(js_literal(literal))
}

fn named_kind(name: &str, nest: bool, kafka: bool) -> Option<ImportedKind> {
    if nest {
        return match name {
            "ClientKafka" | "ClientKafkaProxy" => Some(ImportedKind::KafkaClient),
            "ClientProxyFactory" => Some(ImportedKind::ClientProxyFactory),
            "Transport" => Some(ImportedKind::Transport),
            _ => None,
        };
    }
    kafka.then_some(ImportedKind::KafkaClient)
}

fn is_nest_microservices(source: &str) -> bool {
    source == "@nestjs/microservices" || source.starts_with("@nestjs/microservices/")
}

fn is_kafka_package(source: &str) -> bool {
    KAFKA_PACKAGES.iter().any(|pkg| {
        source == *pkg
            || source
                .strip_prefix(pkg)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

pub(super) fn is_nest_kafka_client_name(name: &str) -> bool {
    matches!(name, "ClientKafka" | "ClientKafkaProxy")
}
