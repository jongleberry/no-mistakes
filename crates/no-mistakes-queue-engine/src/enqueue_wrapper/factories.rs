use crate::extract_helpers::export_name;
use no_mistakes_rule_kernel::config::queues::{EnqueueFactory, QueueFactoryRoles};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

pub(crate) type Factories<'a> = FxHashMap<SymbolId, &'a EnqueueFactory>;

pub fn needs_scoping(source: &str, roles: &QueueFactoryRoles) -> bool {
    source.contains("add")
        || super::returned::candidate(source)
        || roles.enqueue.iter().any(|role| {
            role.positional().is_none() && (source.contains(&role.callee) || source.contains('\\'))
        })
}

pub(crate) fn factories<'a>(
    program: &Program<'_>,
    roles: &'a QueueFactoryRoles,
    scoping: Option<&Scoping>,
) -> Factories<'a> {
    let mut factories = Factories::default();
    if scoping.is_none() || roles.enqueue.iter().all(|role| role.positional().is_some()) {
        return factories;
    }
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind.is_type() {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(spec) = spec else {
                continue;
            };
            if spec.import_kind.is_type() {
                continue;
            }
            let imported = export_name(&spec.imported);
            if let (Some(symbol), Some(role)) = (
                spec.local.symbol_id.get(),
                roles
                    .enqueue
                    .iter()
                    .find(|role| role.callee == imported && role.positional().is_none()),
            ) {
                factories.insert(symbol, role);
            }
        }
    }
    factories
}

#[path = "exports.rs"]
mod exports;
pub(crate) use exports::collect_exports;
