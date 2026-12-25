use super::model::{
    ExportBinding, FileId, FileProjection, ImportBinding, ImportKind, ProjectProjection,
};
use super::options::{compile_options, Options};
use super::pool_ctor::resolves_to_pool_ctor;
use rustc_hash::FxHashMap;

fn exp(
    exported: &str,
    local: &str,
    reexport_file: Option<FileId>,
    spec: Option<&str>,
) -> ExportBinding {
    ExportBinding {
        exported: exported.to_owned(),
        local: local.to_owned(),
        reexport_file,
        reexport_specifier: spec.map(str::to_owned),
        is_type_only: false,
    }
}

fn imp(spec: &str, imported: &str, target_file: Option<FileId>) -> ImportBinding {
    ImportBinding {
        specifier: spec.to_owned(),
        imported: imported.to_owned(),
        kind: ImportKind::Named,
        target_file,
    }
}

#[test]
fn pool_ctor_follows_reexports_imports_and_stops_on_cycles() {
    let (f_direct, f_hop, f_imp, f_imp_hop, f_cyc_a, f_cyc_b, f_dead) = (
        FileId(0),
        FileId(1),
        FileId(2),
        FileId(3),
        FileId(4),
        FileId(5),
        FileId(6),
    );
    let mut imp_reexp_imports = FxHashMap::default();
    imp_reexp_imports.insert("PgPool".to_owned(), imp("pg", "Pool", None));
    let mut imp_hop_imports = FxHashMap::default();
    imp_hop_imports.insert("MyPool".to_owned(), imp("./imp_reexp", "Pool", Some(f_imp)));

    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/direct_reexp.ts".to_owned(),
                exports: vec![
                    exp("Pool", "Pool", None, Some("pg")),
                    exp("Bad", "Bad", None, Some("./missing")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/hop_reexp.ts".to_owned(),
                exports: vec![exp("Pool", "Pool", Some(f_direct), Some("./direct_reexp"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/imp_reexp.ts".to_owned(),
                imports: imp_reexp_imports,
                exports: vec![
                    exp("Pool", "PgPool", None, None),
                    exp("LocalOnly", "unimported", None, None),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/imp_hop.ts".to_owned(),
                imports: imp_hop_imports,
                exports: vec![exp("Pool", "MyPool", None, None)],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle_a.ts".to_owned(),
                exports: vec![exp("Pool", "Pool", Some(f_cyc_b), Some("./cycle_b"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle_b.ts".to_owned(),
                exports: vec![exp("Pool", "Pool", Some(f_cyc_a), Some("./cycle_a"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/dead.ts".to_owned(),
                ..Default::default()
            },
        ],
    };
    let opts = compile_options(&Options::default()).unwrap();
    let check = |s, e, t| resolves_to_pool_ctor(&project, &opts, f_dead, s, e, t);

    assert!(check("pg", "default.Pool", None));
    assert!(!check("other", "Pool", None));
    assert!(check("./hop", "Pool", Some(f_hop)));
    assert!(check("./imp_hop", "Pool", Some(f_imp_hop)));
    assert!(!check("./cycle", "Pool", Some(f_cyc_a)));
    assert!(!check("./direct", "Bad", Some(f_direct)));
    assert!(!check("./imp", "LocalOnly", Some(f_imp)));
    assert!(!check("./dead", "Missing", Some(f_dead)));
}
