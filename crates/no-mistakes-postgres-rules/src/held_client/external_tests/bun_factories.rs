use super::super::external::{allowed_external_calls, is_direct_external_call};
use super::super::model::{
    ArgExpr, CallTarget, CallableKey, ConstructSite, FileId, FileProjection, ImportKind,
    ProjectProjection, ReturnExpr,
};
use super::super::options::{compile_options, Options};
use super::super::tests::{test_exp as exp, test_imp as imp, test_local as local};
use super::{member, site};
use rustc_hash::FxHashMap;

#[test]
fn external_detection_traces_bun_redis_factories_and_stops_cycles() {
    let (f_factory, f_caller, f_reexport) = (FileId(0), FileId(1), FileId(2));
    let callable = |id| CallTarget::RepoCallable {
        callee: CallableKey {
            file: f_factory,
            callable_id: id,
        },
        specifier: Some("./factory".to_owned()),
        export_path: None,
        target_export: None,
    };
    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/factory.ts".to_owned(),
                imports: FxHashMap::from_iter([
                    (
                        "redis".to_owned(),
                        imp("bun", "redis", ImportKind::Named, None),
                    ),
                    ("sql".to_owned(), imp("bun", "sql", ImportKind::Named, None)),
                ]),
                callable_returns: FxHashMap::from_iter([
                    (1, vec![ReturnExpr::Expr(local(0, "redis"))]),
                    (
                        2,
                        vec![ReturnExpr::Construct(ConstructSite {
                            offset: 5,
                            specifier: "bun".to_owned(),
                            export_path: "RedisClient".to_owned(),
                            target_file: None,
                        })],
                    ),
                    (
                        6,
                        vec![ReturnExpr::Construct(ConstructSite {
                            offset: 6,
                            specifier: "./reexport".to_owned(),
                            export_path: "RedisClient".to_owned(),
                            target_file: Some(f_reexport),
                        })],
                    ),
                    (3, vec![ReturnExpr::Expr(local(0, "sql"))]),
                    (4, vec![ReturnExpr::Expr(ArgExpr::Call(99))]),
                    (5, vec![ReturnExpr::Expr(local(1, "redis"))]),
                ]),
                call_sites: vec![site(99, local(0, "selfCycle"), callable(4))],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                call_sites: vec![
                    site(10, local(0, "makeImported"), callable(1)),
                    site(11, local(0, "makeCtor"), callable(2)),
                    site(12, local(0, "makeSql"), callable(3)),
                    site(13, local(0, "makeCycle"), callable(4)),
                    site(14, local(0, "makeShadowed"), callable(5)),
                    site(15, local(0, "makeReexportCtor"), callable(6)),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/reexport.ts".to_owned(),
                exports: vec![exp("RedisClient", "RedisClient", None, Some("bun"))],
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
    let m = |off, call_off| {
        site(
            off,
            member(ArgExpr::Call(call_off), "get"),
            CallTarget::Unknown,
        )
    };

    for (off, call_off, want) in [
        (1, 10, true),
        (2, 11, true),
        (3, 12, false),
        (4, 13, false),
        (5, 14, false),
        (6, 15, true),
    ] {
        let s = m(off, call_off);
        assert_eq!(
            is_direct_external_call(&project, &default_opts, f_caller, &s),
            want,
            "default factory off={off}"
        );
        assert!(
            !is_direct_external_call(&project, &allow_bun, f_caller, &s),
            "allow bun factory off={off}"
        );
        assert_eq!(
            allowed_external_calls(&project, &allow_bun, f_caller, &s)
                .next()
                .is_some(),
            want,
            "exempt bun factory off={off}"
        );
    }
}
