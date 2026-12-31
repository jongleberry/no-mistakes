use super::{CheckFactMap, NodeId, Path, TsFactLookup};
use no_mistakes_core::codebase::ts_symbols::{Export, ExportKind, FileSymbols};

/// One graph node may expose both a local alias and a value. Plain barrels
/// forward both until a local alias takes over the type namespace.
pub(crate) fn paired_alias(symbols: &FileSymbols, export: &Export) -> bool {
    matches!(export.kind, ExportKind::TypeAlias)
        && symbols.exports.iter().any(|other| {
            other.name == export.name && !other.is_type_only && other.kind == ExportKind::Const
        })
}

pub(super) fn shadows(facts: &CheckFactMap, relay: &NodeId) -> bool {
    let Some((path, name)) = relay.as_symbol() else {
        return false;
    };
    facts
        .get_ts_facts(path)
        .and_then(|ts| ts.symbols.as_ref())
        .is_some_and(|symbols| {
            symbols
                .exports
                .iter()
                .any(|export| export.name == name && paired_alias(symbols, export))
        })
}

/// Selector edges combine all uses of a named import. Inspect its resolved
/// references for mixed uses and erased value queries such as `typeof X`.
pub(super) fn reads_alias(
    facts: &CheckFactMap,
    importer: &Path,
    node: &NodeId,
    typed: bool,
) -> Option<bool> {
    let (_, name) = node.as_symbol()?;
    let module = facts.get_ts_facts(importer)?.module_bindings.as_ref()?;
    let mut source = None;
    let mut matched = false;
    let mut reads = false;
    for import in &module.imports {
        for binding in import.bindings.iter().filter(|b| b.imported == name) {
            if source
                .replace(&import.specifier)
                .is_some_and(|s| s != &import.specifier)
            {
                return None;
            }
            matched = true;
            let local = module.bindings.get(binding.binding_id)?;
            reads |=
                local.references.is_empty() && (typed || binding.type_only || import.type_only);
            reads |= local.references.iter().any(|r| {
                r.type_only
                    && !r.type_query
                    && !module.exports.iter().any(|e| {
                        e.specifier.is_none()
                            && e.local == binding.local
                            && e.span.start <= r.span.start
                            && r.span.end <= e.span.end
                    })
            });
        }
    }
    matched.then_some(reads)
}
