use super::super::external::{allowed_external_calls, is_direct_external_call};
use super::super::model::{
    ArgExpr, BindingConstruct, CallTarget, ConstructSite, FileId, FileProjection, ImportKind,
    ProjectProjection,
};
use super::super::options::{compile_options, Options};
use super::super::tests::{
    test_alias as alias, test_exp as exp, test_imp as imp, test_local as local,
};
use super::{member, site};
use rustc_hash::FxHashMap;

#[test]
fn external_detection_covers_bun_redis_and_allow_modules() {
    let (f_cache, f_caller, f_shadowed) = (FileId(0), FileId(1), FileId(2));
    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/cache.ts".to_owned(),
                local_aliases: vec![alias(0, "sharedCache", member(local(0, "Bun"), "redis"))],
                exports: vec![
                    exp("sharedCache", "sharedCache", None, None),
                    exp("reexpRedis", "redis", None, Some("bun")),
                    exp("reexpSql", "sql", None, Some("bun")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                imports: FxHashMap::from_iter([
                    (
                        "redis".to_owned(),
                        imp("bun", "redis", ImportKind::Named, None),
                    ),
                    ("sql".to_owned(), imp("bun", "sql", ImportKind::Named, None)),
                    (
                        "bunNs".to_owned(),
                        imp("bun", "*", ImportKind::Namespace, None),
                    ),
                    (
                        "bunDef".to_owned(),
                        imp("bun", "default", ImportKind::Default, None),
                    ),
                    (
                        "sharedCache".to_owned(),
                        imp("./cache", "sharedCache", ImportKind::Named, Some(f_cache)),
                    ),
                    (
                        "reexpRedis".to_owned(),
                        imp("./cache", "reexpRedis", ImportKind::Named, Some(f_cache)),
                    ),
                    (
                        "reexpSql".to_owned(),
                        imp("./cache", "reexpSql", ImportKind::Named, Some(f_cache)),
                    ),
                ]),
                binding_constructs: vec![BindingConstruct {
                    scope: 0,
                    name: "bunClient".to_owned(),
                    construct: ConstructSite {
                        offset: 30,
                        specifier: "bun".to_owned(),
                        export_path: "RedisClient".to_owned(),
                        target_file: None,
                    },
                }],
                call_sites: vec![site(
                    40,
                    member(member(local(0, "Bun"), "redis"), "dup"),
                    CallTarget::Unknown,
                )],
                ..Default::default()
            },
            FileProjection {
                path: "src/shadowed.ts".to_owned(),
                local_aliases: vec![alias(0, "Bun", ArgExpr::Object(FxHashMap::default()))],
                ..Default::default()
            },
        ],
    };

    let default_opts = compile_options(&Options::default()).unwrap();
    let allow_bun = compile_options(&Options {
        allow_modules: vec!["bun".to_owned()],
        ..Default::default()
    })
    .unwrap();
    let allow_redis = compile_options(&Options {
        allow_modules: vec!["redis".to_owned()],
        ..Default::default()
    })
    .unwrap();
    let m = |off, recv| site(off, member(recv, "get"), CallTarget::Unknown);
    let cases = [
        (f_caller, m(1, member(local(0, "Bun"), "redis")), true),
        (
            f_caller,
            m(2, member(member(local(0, "globalThis"), "Bun"), "redis")),
            true,
        ),
        (f_caller, m(3, member(local(0, "Bun"), "sql")), false),
        (f_caller, m(4, local(0, "redis")), true),
        (f_caller, m(5, local(0, "sql")), false),
        (f_caller, m(6, member(local(0, "bunNs"), "redis")), true),
        (f_caller, m(7, member(local(0, "bunNs"), "sql")), false),
        (f_caller, m(8, member(local(0, "bunDef"), "redis")), true),
        (f_caller, m(9, local(0, "bunClient")), true),
        (f_caller, m(10, local(0, "sharedCache")), true),
        (f_caller, m(11, local(0, "reexpRedis")), true),
        (f_caller, m(12, local(0, "reexpSql")), false),
        (f_caller, m(13, ArgExpr::Call(40)), true),
        (f_caller, m(14, local(1, "Bun")), false),
        (f_shadowed, m(15, member(local(0, "Bun"), "redis")), false),
    ];
    for (file, s, want) in cases {
        assert_eq!(
            is_direct_external_call(&project, &default_opts, file, &s),
            want,
            "default off={}",
            s.offset
        );
        assert!(
            !is_direct_external_call(&project, &allow_bun, file, &s),
            "allow bun off={}",
            s.offset
        );
        assert_eq!(
            allowed_external_calls(&project, &allow_bun, file, &s)
                .next()
                .is_some(),
            want,
            "exempt bun off={}",
            s.offset
        );
        assert_eq!(
            is_direct_external_call(&project, &allow_redis, file, &s),
            want,
            "allow redis off={}",
            s.offset
        );
    }
    let explicit_bun = compile_options(&Options {
        external_modules: vec!["bun".to_owned()],
        ..Default::default()
    })
    .unwrap();
    assert!(is_direct_external_call(
        &project,
        &explicit_bun,
        f_caller,
        &m(16, local(0, "sql"))
    ));
}
