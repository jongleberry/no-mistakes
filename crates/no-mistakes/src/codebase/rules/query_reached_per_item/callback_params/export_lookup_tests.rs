use super::{lookup_exported_binding, ExportLookup};
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::extract::{ExportedBinding, ImportedBinding, ImportedBindingKind};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn export_lookup_handles_depth_and_missing_files() {
    let entry = PathBuf::from("src/entry.mts");
    let mut entry_ts = TsFileFacts::default();
    entry_ts.exported_bindings.push(ExportedBinding {
        specifier: Some("./missing.mts".into()),
        local: "x".into(),
        exported: "badSpec".into(),
    });
    entry_ts.imported_bindings.push(ImportedBinding {
        specifier: "./missing.mts".into(),
        imported: "x".into(),
        local: "badImp".into(),
        kind: ImportedBindingKind::Named,
        is_type_only: false,
    });
    entry_ts.exported_bindings.push(ExportedBinding {
        specifier: None,
        local: "badImp".into(),
        exported: "badImp".into(),
    });
    entry_ts.star_reexport_specifiers.push("./missing.mts".into());

    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        entry.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(entry_ts),
            ..CheckFileFacts::default()
        }),
    );
    let graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        PathBuf::new(),
        HashMap::new(),
        HashMap::new(),
    );

    assert_eq!(lookup_exported_binding(&graph, &facts, &entry, "x", 4), ExportLookup::Ambiguous);
    assert_eq!(lookup_exported_binding(&graph, &facts, std::path::Path::new("missing.mts"), "x", 0), ExportLookup::Ambiguous);
    assert_eq!(lookup_exported_binding(&graph, &facts, &entry, "badSpec", 0), ExportLookup::Ambiguous);
    assert_eq!(lookup_exported_binding(&graph, &facts, &entry, "badImp", 0), ExportLookup::Ambiguous);
    assert_eq!(lookup_exported_binding(&graph, &facts, &entry, "default", 0), ExportLookup::Missing);
    assert_eq!(lookup_exported_binding(&graph, &facts, &entry, "starMiss", 0), ExportLookup::Ambiguous);
}
