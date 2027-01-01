use super::{lookup_exported_binding, ExportLookup};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{
    ExportedBinding, ImportedBinding, ImportedBindingKind,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::collections::HashMap;
use std::path::PathBuf;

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
    entry_ts
        .star_reexport_specifiers
        .push("./missing.mts".into());

    let mut facts = CheckFactMap::default();
    facts
        .ts
        .insert(entry.clone(), crate::tests::file_facts(entry_ts));
    let graph = no_mistakes_core::codebase::dependencies::graph::from_raw_maps(
        PathBuf::new(),
        HashMap::new(),
        HashMap::new(),
    );

    assert_eq!(
        lookup_exported_binding(&graph, &facts, &entry, "x", 4),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, std::path::Path::new("missing.mts"), "x", 0),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, &entry, "badSpec", 0),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, &entry, "badImp", 0),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, &entry, "default", 0),
        ExportLookup::Missing
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, &entry, "starMiss", 0),
        ExportLookup::Ambiguous
    );
}

#[test]
fn export_lookup_handles_star_cycles_diamonds_and_conflicts() {
    use no_mistakes_core::codebase::dependencies::graph::{from_raw_maps, ImportTarget};

    let mut facts = CheckFactMap::default();
    let mut graph = from_raw_maps(PathBuf::new(), HashMap::new(), HashMap::new());
    let mut add_file = |path: &str, stars: &[(&str, Option<&str>)], exported: Option<&str>| {
        let p = PathBuf::from(path);
        let mut ts = TsFileFacts::default();
        for (spec, target) in stars {
            ts.star_reexport_specifiers.push((*spec).to_string());
            if let Some(target_path) = target {
                graph.insert_import_target(
                    &p,
                    *spec,
                    ImportTarget::File(std::sync::Arc::from(std::path::Path::new(target_path))),
                );
            }
        }
        if let Some(name) = exported {
            ts.exported_bindings.push(ExportedBinding {
                specifier: None,
                local: name.to_string(),
                exported: name.to_string(),
            });
        }
        facts.ts.insert(p, crate::tests::file_facts(ts));
    };

    add_file("src/leaf.mts", &[], Some("cb"));
    add_file("src/other.mts", &[], Some("cb"));
    add_file(
        "src/cyc-a.mts",
        &[
            ("./cyc-b.mjs", Some("src/cyc-b.mts")),
            ("./leaf.mjs", Some("src/leaf.mts")),
        ],
        None,
    );
    add_file(
        "src/cyc-b.mts",
        &[("./cyc-a.mjs", Some("src/cyc-a.mts"))],
        None,
    );
    add_file(
        "src/c4-1.mts",
        &[
            ("./c4-2.mjs", Some("src/c4-2.mts")),
            ("./leaf.mjs", Some("src/leaf.mts")),
        ],
        None,
    );
    add_file(
        "src/c4-2.mts",
        &[("./c4-3.mjs", Some("src/c4-3.mts"))],
        None,
    );
    add_file(
        "src/c4-3.mts",
        &[("./c4-4.mjs", Some("src/c4-4.mts"))],
        None,
    );
    add_file(
        "src/c4-4.mts",
        &[("./c4-1.mjs", Some("src/c4-1.mts"))],
        None,
    );
    add_file(
        "src/conf-a.mts",
        &[
            ("./conf-b.mjs", Some("src/conf-b.mts")),
            ("./leaf.mjs", Some("src/leaf.mts")),
        ],
        None,
    );
    add_file(
        "src/conf-b.mts",
        &[
            ("./conf-a.mjs", Some("src/conf-a.mts")),
            ("./other.mjs", Some("src/other.mts")),
        ],
        None,
    );
    add_file(
        "src/unres-a.mts",
        &[
            ("./unres-b.mjs", Some("src/unres-b.mts")),
            ("./leaf.mjs", Some("src/leaf.mts")),
        ],
        None,
    );
    add_file(
        "src/unres-b.mts",
        &[
            ("./unres-a.mjs", Some("src/unres-a.mts")),
            ("./missing.mjs", None),
        ],
        None,
    );
    add_file(
        "src/empty-a.mts",
        &[("./empty-b.mjs", Some("src/empty-b.mts"))],
        None,
    );
    add_file(
        "src/empty-b.mts",
        &[("./empty-a.mjs", Some("src/empty-a.mts"))],
        None,
    );
    add_file(
        "src/dia-top.mts",
        &[
            ("./dia-l.mjs", Some("src/dia-l.mts")),
            ("./dia-r.mjs", Some("src/dia-r.mts")),
        ],
        None,
    );
    add_file(
        "src/dia-l.mts",
        &[("./leaf.mjs", Some("src/leaf.mts"))],
        None,
    );
    add_file(
        "src/dia-r.mts",
        &[("./leaf.mjs", Some("src/leaf.mts"))],
        None,
    );
    add_file("src/d1.mts", &[("./d2.mjs", Some("src/d2.mts"))], None);
    add_file("src/d2.mts", &[("./d3.mjs", Some("src/d3.mts"))], None);
    add_file("src/d3.mts", &[("./d4.mjs", Some("src/d4.mts"))], None);
    add_file("src/d4.mts", &[("./leaf.mjs", Some("src/leaf.mts"))], None);

    let leaf = ExportLookup::Target(PathBuf::from("src/leaf.mts"), "cb".into());
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/cyc-a.mts"),
            "cb",
            0
        ),
        leaf
    );
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/c4-1.mts"),
            "cb",
            0
        ),
        leaf
    );
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/dia-top.mts"),
            "cb",
            0
        ),
        leaf
    );
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/conf-a.mts"),
            "cb",
            0
        ),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/unres-a.mts"),
            "cb",
            0
        ),
        ExportLookup::Ambiguous
    );
    assert_eq!(
        lookup_exported_binding(
            &graph,
            &facts,
            std::path::Path::new("src/empty-a.mts"),
            "cb",
            0
        ),
        ExportLookup::Missing
    );
    assert_eq!(
        lookup_exported_binding(&graph, &facts, std::path::Path::new("src/d1.mts"), "cb", 0),
        ExportLookup::Ambiguous
    );
}
