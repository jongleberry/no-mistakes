use super::model::{
    ArgExpr, BindingConstruct, ConstructSite, FileId, FileProjection, ImportKind, ParamDecl,
    PoolId, ProjectProjection,
};
use super::options::{compile_options, Options};
use super::pools::{ExprResolution, PoolResolver};
use super::tests::{test_alias as alias, test_exp as exp, test_imp as imp, test_local as local};
use rustc_hash::FxHashMap;

fn member(name: &str, prop: &str) -> ArgExpr {
    ArgExpr::Member(Box::new(local(0, name)), prop.to_owned())
}

fn star_file(path: String, star_reexports: Vec<FileId>) -> FileProjection {
    FileProjection {
        path,
        star_reexports,
        ..Default::default()
    }
}

#[test]
fn pool_resolver_memoizes_diamond_barrels_and_covers_member_and_alias_paths() {
    let mut files: Vec<FileProjection> = Vec::new();
    let (leaf_id, alt_leaf_id) = (FileId(0), FileId(1));
    let pg_pool = |offset| BindingConstruct {
        scope: 0,
        name: "pool".to_owned(),
        construct: ConstructSite {
            offset,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        },
    };
    files.push(FileProjection {
        path: "src/leaf.ts".to_owned(),
        binding_constructs: vec![pg_pool(10)],
        local_aliases: vec![
            alias(0, "aliasPool", local(0, "pool")),
            alias(0, "loopA", local(0, "loopB")),
            alias(0, "loopB", local(0, "loopA")),
            alias(1, "localRef", local(0, "aliasPool")),
            alias(1, "localCycle", local(1, "localCycle")),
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
        binding_constructs: vec![pg_pool(20)],
        exports: vec![exp("pool", "pool", None, None)],
        ..Default::default()
    });

    let mut prev_pair = (leaf_id, leaf_id);
    for layer in 0..24 {
        let a = FileId(files.len() as u32);
        files.push(star_file(
            format!("src/d_{layer}_a.ts"),
            vec![prev_pair.0, prev_pair.1],
        ));
        let b = FileId(files.len() as u32);
        files.push(star_file(
            format!("src/d_{layer}_b.ts"),
            vec![prev_pair.0, prev_pair.1],
        ));
        prev_pair = (a, b);
    }

    let top_diamond = FileId(files.len() as u32);
    files.push(star_file(
        "src/top.ts".to_owned(),
        vec![prev_pair.0, prev_pair.1],
    ));
    let ambig_id = FileId(files.len() as u32);
    files.push(star_file(
        "src/ambig.ts".to_owned(),
        vec![leaf_id, alt_leaf_id],
    ));
    let ambig_parent = FileId(files.len() as u32);
    files.push(star_file("src/ambig_parent.ts".to_owned(), vec![ambig_id]));
    let cycle_id = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/exp_cycle.ts".to_owned(),
        exports: vec![exp("pool", "pool", Some(cycle_id), Some("./exp_cycle"))],
        ..Default::default()
    });

    let consumer_id = FileId(files.len() as u32);
    files.push(FileProjection {
        path: "src/consumer.ts".to_owned(),
        imports: FxHashMap::from_iter([
            (
                "ns".to_owned(),
                imp("./top", "*", ImportKind::Namespace, Some(top_diamond)),
            ),
            (
                "nsAmbig".to_owned(),
                imp(
                    "./ambig_parent",
                    "*",
                    ImportKind::Namespace,
                    Some(ambig_parent),
                ),
            ),
            (
                "nsMissing".to_owned(),
                imp("./gone", "*", ImportKind::Namespace, None),
            ),
            (
                "named".to_owned(),
                imp("./top", "pool", ImportKind::Named, Some(top_diamond)),
            ),
            (
                "namedMissing".to_owned(),
                imp("./gone", "pool", ImportKind::Named, None),
            ),
            (
                "cyc".to_owned(),
                imp("./exp_cycle", "pool", ImportKind::Named, Some(cycle_id)),
            ),
        ]),
        ..Default::default()
    });

    let project = ProjectProjection { files };
    let opts = compile_options(&Options::default()).unwrap();
    let resolver = PoolResolver::build(&project, &opts);
    let expected = ExprResolution::Pool(PoolId {
        file: leaf_id,
        construct_offset: 10,
    });
    let resolve = |f, c, e| resolver.resolve_expr(f, c, &e);
    for (file, caller, expr, want) in [
        (consumer_id, None, member("ns", "pool"), expected),
        (consumer_id, None, local(0, "named"), expected),
        (
            consumer_id,
            None,
            member("nsAmbig", "pool"),
            ExprResolution::Other,
        ),
        (
            consumer_id,
            None,
            member("nsMissing", "pool"),
            ExprResolution::Other,
        ),
        (
            consumer_id,
            None,
            member("named", "pool"),
            ExprResolution::Other,
        ),
        (
            consumer_id,
            None,
            member("unknown", "pool"),
            ExprResolution::Other,
        ),
        (
            consumer_id,
            None,
            ArgExpr::Member(Box::new(ArgExpr::Unknown), "pool".to_owned()),
            ExprResolution::Other,
        ),
        (
            consumer_id,
            None,
            local(0, "namedMissing"),
            ExprResolution::Other,
        ),
        (consumer_id, None, local(0, "cyc"), ExprResolution::Other),
        (leaf_id, Some(5), local(1, "p"), ExprResolution::Param(0)),
        (leaf_id, Some(99), local(1, "p"), ExprResolution::Other),
        (leaf_id, Some(5), local(1, "localRef"), expected),
        (
            leaf_id,
            Some(5),
            local(1, "localCycle"),
            ExprResolution::Other,
        ),
        (leaf_id, None, local(0, "loopA"), ExprResolution::Other),
        (leaf_id, None, ArgExpr::Callable(1), ExprResolution::Other),
        (leaf_id, None, ArgExpr::Unknown, ExprResolution::Other),
    ] {
        assert_eq!(resolve(file, caller, expr), want);
    }
}
