#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct StarExportKey {
    name: String,
    namespace: StarExportNamespace,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
enum StarExportNamespace {
    Type,
    Value,
}

fn explicit_export_keys(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
) -> HashSet<StarExportKey> {
    symbols
        .exports
        .iter()
        .filter(|export| export.name != "*")
        .map(|export| star_export_key(export, false))
        .collect()
}

fn star_export_key(
    export: &crate::codebase::ts_symbols::Export,
    force_type: bool,
) -> StarExportKey {
    StarExportKey {
        name: export_symbol_name(export),
        namespace: if force_type || export.is_type_only {
            StarExportNamespace::Type
        } else {
            StarExportNamespace::Value
        },
    }
}

fn external_star_key(name: &str, typed: bool) -> StarExportKey {
    StarExportKey {
        name: name.to_string(),
        namespace: if typed {
            StarExportNamespace::Type
        } else {
            StarExportNamespace::Value
        },
    }
}

fn star_edge_namespace(kind: &EdgeKind) -> Option<StarExportNamespace> {
    match kind {
        EdgeKind::Import | EdgeKind::WorkspaceImport | EdgeKind::SymbolReexport => {
            Some(StarExportNamespace::Value)
        }
        EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport | EdgeKind::SymbolTypeReexport => {
            Some(StarExportNamespace::Type)
        }
        _ => None,
    }
}

fn merge_external_star_origin(
    exports: &mut ExternalStarExports,
    key: StarExportKey,
    mut origin: ExternalStarSymbol,
) {
    if let Some(prior) = exports.get(&key) {
        if prior.blocked || origin.blocked || prior.file != origin.file || prior.name != origin.name
        {
            origin.blocked = true;
            origin.external |= prior.external;
        } else {
            origin.typed &= prior.typed;
        }
    }
    exports.insert(key, origin);
}
