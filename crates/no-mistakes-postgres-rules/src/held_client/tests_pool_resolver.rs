use super::model::{
    ArgExpr, ExportBinding, FileId, FileProjection, ImportBinding, ImportKind, LocalAlias,
    ModuleConstruct, ParamDecl, PoolId, ProjectProjection,
};
use super::options::{compile_options, Options};
use super::pools::{ExprResolution, PoolResolver};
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
    }
}

fn imp(spec: &str, imported: &str, kind: ImportKind, target_file: Option<FileId>) -> ImportBinding {
    ImportBinding {
        specifier: spec.to_owned(),
        imported: imported.to_owned(),
        kind,
        target_file,
    }
}

fn local(scope: usize, name: &str) -> ArgExpr {
    ArgExpr::Local {
        scope,
        name: name.to_owned(),
    }
}

fn member(name: &str, prop: &str) -> ArgExpr {
    ArgExpr::Member(Box::new(local(0, name)), prop.to_owned())
}

#[test]
fn pool_resolver_memoizes_diamond_barrels_and_covers_member_and_alias_paths() {
    let mut files: Vec<FileProjection> = Vec::new();
    let leaf_id = FileId(0);
    let alt_leaf_id = FileId(1);
    files.push(FileProjection {
        path: "src/leaf.ts".to_owned(),
        module_constructs: vec![ModuleConstruct {
            name: "pool".to_owned(),
            offset: 10,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        }],
        local_aliases: vec![
            LocalAlias {
                scope: 0,
                name: "aliasPool".to_owned(),
                target: local(0, "pool"),
            },
            LocalAlias {
                scope: 0,
                name: "loopA".to_owned(),
                target: local(0, "loopB"),
            },
            LocalAlias {
                scope: 0,
                name: "loopB".to_owned(),
                target: local(0, "loopA"),
            },
            LocalAlias {
                scope: 1,
                name: "localRef".to_owned(),
                target: local(0, "aliasPool"),
            },
            LocalAlias {
                scope: 1,
                name: "localCycle".to_owned(),
                target: local(1, "localCycle"),
            },
        ],
        parameters: vec![ParamDecl {
            owner: 5,
            index: 0,
            scope: 1,
            name: "p".to_owned(),
        }],
        exports: vec![
            exp("pool", "aliasPool", None, None),
            exp("loop", "loopA", None, None),
        ],
        ..Default::default()
    });
    files.push(FileProjection {
        path: "src/alt_leaf.ts".to_owned(),
        module_constructs: vec![ModuleConstruct {
            name: "pool".to_owned(),
            offset: 20,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        }],
        exports: vec![exp("pool", "pool", None, None)],
        ..Default::default()
    });

    let mut prev_pair = (leaf_id, leaf_id);
    for layer in 0..24 {
        let a = FileId(files.len() as u32);
        files.push(FileProjection {
            path: format!("src/d_{layer}_a.ts"),
            star_reexports: vec![prev_pair.0, prev_pair.1],
            ..Default::default()
        });
        let b = FileId(files.len() as u32);
        files.push(FileProjection {
            path: format!("src/d_{layer}_b.ts"),
            star_reexports: vec![prev_pair.0, prev_pair.1],
            ..Default::default()
        });
        prev_pair = (a, b);
    }

    let top_diamond = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/top.ts".to_owned(),
        star_reexports: vec![prev_pair.0, prev_pair.1],
        ..Default::default()
    });

    let ambig_id = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/ambig.ts".to_owned(),
        star_reexports: vec![leaf_id, alt_leaf_id],
        ..Default::default()
    });
    let ambig_parent = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/ambig_parent.ts".to_owned(),
        star_reexports: vec![ambig_id],
        ..Default::default()
    });

    let cycle_id = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/exp_cycle.ts".to_owned(),
        exports: vec![exp("pool", "pool", Some(cycle_id), Some("./exp_cycle"))],
        ..Default::default()
    });

    let mut consumer_imports = FxHashMap::default();
    consumer_imports.insert(
        "ns".to_owned(),
        imp("./top", "*", ImportKind::Namespace, Some(top_diamond)),
    );
    consumer_imports.insert(
        "nsAmbig".to_owned(),
        imp(
            "./ambig_parent",
            "*",
            ImportKind::Namespace,
            Some(ambig_parent),
        ),
    );
    consumer_imports.insert(
        "nsMissing".to_owned(),
        imp("./gone", "*", ImportKind::Namespace, None),
    );
    consumer_imports.insert(
        "named".to_owned(),
        imp("./top", "pool", ImportKind::Named, Some(top_diamond)),
    );
    consumer_imports.insert(
        "namedMissing".to_owned(),
        imp("./gone", "pool", ImportKind::Named, None),
    );
    consumer_imports.insert(
        "cyc".to_owned(),
        imp("./exp_cycle", "pool", ImportKind::Named, Some(cycle_id)),
    );

    let consumer_id = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/consumer.ts".to_owned(),
        imports: consumer_imports,
        ..Default::default()
    });

    let project = ProjectProjection { files };
    let opts = compile_options(&Options::default()).unwrap();
    let resolver = PoolResolver::build(&project, &opts);
    let expected = ExprResolution::Pool(PoolId {
        file: leaf_id,
        construct_offset: 10,
    });

    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &member("ns", "pool")),
        expected
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &local(0, "named")),
        expected
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &member("nsAmbig", "pool")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &member("nsMissing", "pool")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &member("named", "pool")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &member("unknown", "pool")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(
            consumer_id,
            None,
            &ArgExpr::Member(Box::new(ArgExpr::Unknown), "pool".to_owned())
        ),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &local(0, "namedMissing")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(consumer_id, None, &local(0, "cyc")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, Some(5), &local(1, "p")),
        ExprResolution::Param(0)
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, Some(99), &local(1, "p")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, Some(5), &local(1, "localRef")),
        expected
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, Some(5), &local(1, "localCycle")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, None, &local(0, "loopA")),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, None, &ArgExpr::Callable(1)),
        ExprResolution::Other
    );
    assert_eq!(
        resolver.resolve_expr(leaf_id, None, &ArgExpr::Unknown),
        ExprResolution::Other
    );
}
