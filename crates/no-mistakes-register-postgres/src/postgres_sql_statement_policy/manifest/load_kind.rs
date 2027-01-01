use super::Scope;
use no_mistakes_core::codebase::ts_resolver::ImportResolverFacade;
use no_mistakes_ts_facts::extract::ImportKind;
use std::path::Path;

/// Node conditional-export conditions depend on the importing file's emitted
/// module format. TypeScript makes `.ts` and `.js` ambiguous under Node16 and
/// NodeNext: the nearest package manifest decides whether a value import emits
/// as ESM or as a CommonJS require. Explicit extensions keep their fixed kind.
pub(super) fn import_kind(path: &Path, resolver: Scope<'_>) -> ImportKind {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("cts" | "cjs") => ImportKind::Require,
        Some("mts" | "mjs") => ImportKind::Static,
        _ if node_next_commonjs(path, resolver) => ImportKind::Require,
        _ => ImportKind::Static,
    }
}

fn node_next_commonjs(path: &Path, resolver: Scope<'_>) -> bool {
    let Some(resolver) = resolver else {
        return false;
    };
    matches!(resolver.compiler_module(path), Some("node16" | "nodenext"))
        && resolver.package_type_for_file(path) != Some("module")
}
