/// How `export { name } from` is recorded for a file that imports a selector target.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NamedReexport {
    /// The importing file depends on the named export.
    KeepFile,
    /// An inert module that does not bind the name relays that export only.
    RelaySymbol,
}

/// A value `export { name } from` on an inert module that does not bind `name`.
/// The export symbol relays that one name. A star, a type re-export, a local
/// binding, or a module that runs code at load stays on the file.
fn named_reexport_edge(
    inputs: &ExportEdgeInputs<'_>,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    export_name: &str,
    imported: &str,
    is_type_only: bool,
    target: &Path,
) -> Option<Edge> {
    if is_type_only || imported == "*" || !file_facts.inert_module_body {
        return None;
    }
    let binds_name = inputs.symbols.imports.iter().any(|import| {
        !import.is_type_only && (import.imported == imported || import.local == imported)
    });
    if binds_name {
        return None;
    }
    Some((
        NodeId::symbol_in(inputs.interner, inputs.path, export_name),
        NodeId::symbol_in(inputs.interner, target, imported),
        EdgeKind::SymbolReexport,
    ))
}
