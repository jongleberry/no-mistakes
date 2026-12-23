use super::external::is_direct_external_call;
use super::model::{
    ArgExpr, BindingConstruct, CallSite, CallTarget, ConstructSite, FileId, FileProjection,
    ImportKind, ProjectProjection,
};
use super::options::{compile_options, Options};
use super::tests::{test_alias as alias, test_exp as exp, test_imp as imp, test_local as local};
use rustc_hash::FxHashMap;

fn member(inner: ArgExpr, prop: &str) -> ArgExpr {
    ArgExpr::Member(Box::new(inner), prop.to_owned())
}

fn site(offset: u32, callee_expr: ArgExpr, target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset,
        end: 0,
        awaited: true,
        callback_join: false,
        source_callee: "call".to_owned(),
        callee_expr,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target,
    }
}

#[test]
fn external_detection_covers_globals_receivers_aliases_and_exports() {
    let (f_ext, f_reexp, f_star, f_cycle, f_caller) =
        (FileId(0), FileId(1), FileId(2), FileId(3), FileId(4));
    let redis_call = |offset| {
        site(
            offset,
            ArgExpr::Unknown,
            CallTarget::PackageExport {
                specifier: "redis".to_owned(),
                export_path: "createClient".to_owned(),
            },
        )
    };
    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/ext.ts".to_owned(),
                imports: FxHashMap::from_iter([(
                    "axios".to_owned(),
                    imp("axios", "default", ImportKind::Default, None),
                )]),
                binding_constructs: vec![BindingConstruct {
                    scope: 0,
                    name: "redisCtor".to_owned(),
                    construct: ConstructSite {
                        offset: 5,
                        specifier: "ioredis".to_owned(),
                        export_path: "default".to_owned(),
                        target_file: None,
                    },
                }],
                call_sites: vec![redis_call(10)],
                local_aliases: vec![
                    alias(0, "aliasAxios", local(0, "axios")),
                    alias(0, "aliasCall", ArgExpr::Call(10)),
                    alias(0, "aliasUnknown", ArgExpr::Unknown),
                    alias(0, "loopA", local(0, "loopA")),
                ],
                exports: vec![
                    exp("client", "aliasCall", None, None),
                    exp("ax", "aliasAxios", None, None),
                    exp("ctor", "redisCtor", None, None),
                    exp("unk", "aliasUnknown", None, None),
                    exp("loop", "loopA", None, None),
                    exp("directPkg", "createClient", None, Some("redis")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/reexp.ts".to_owned(),
                exports: vec![
                    exp("client", "client", Some(f_ext), Some("./ext")),
                    exp("directPkg", "directPkg", Some(f_ext), Some("./ext")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/star.ts".to_owned(),
                star_reexports: vec![f_ext],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle.ts".to_owned(),
                exports: vec![exp("c", "c", Some(f_cycle), Some("./cycle"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                imports: FxHashMap::from_iter([
                    (
                        "nsPkg".to_owned(),
                        imp("redis", "*", ImportKind::Namespace, None),
                    ),
                    (
                        "nsRepo".to_owned(),
                        imp("./star", "*", ImportKind::Namespace, Some(f_star)),
                    ),
                    (
                        "repoClient".to_owned(),
                        imp("./reexp", "client", ImportKind::Named, Some(f_reexp)),
                    ),
                    (
                        "cycClient".to_owned(),
                        imp("./cycle", "c", ImportKind::Named, Some(f_cycle)),
                    ),
                ]),
                local_aliases: vec![
                    alias(1, "localAlias", local(0, "repoClient")),
                    alias(1, "localCycle", local(1, "localCycle")),
                ],
                call_sites: vec![redis_call(20)],
                ..Default::default()
            },
        ],
    };

    let opts = compile_options(&Options {
        external_modules: vec!["axios".to_owned(), "redis".to_owned(), "ioredis".to_owned()],
        ..Default::default()
    })
    .unwrap();
    let check = |s: CallSite| is_direct_external_call(&project, &opts, f_caller, &s);
    let m = |off, recv| site(off, member(recv, "get"), CallTarget::Unknown);

    assert!(check(site(
        1,
        ArgExpr::Unknown,
        CallTarget::PackageExport {
            specifier: "axios".to_owned(),
            export_path: "get".to_owned(),
        },
    )));
    for (s, want) in [
        (site(2, local(0, "fetch"), CallTarget::Unknown), true),
        (
            site(
                3,
                member(local(0, "globalThis"), "fetch"),
                CallTarget::Unknown,
            ),
            true,
        ),
        (m(4, member(local(0, "nsPkg"), "sub")), true),
        (m(5, member(local(0, "nsRepo"), "directPkg")), true),
        (m(6, member(local(0, "nsRepo"), "ax")), true),
        (m(7, member(local(0, "nsRepo"), "ctor")), true),
        (m(8, local(1, "localAlias")), true),
        (m(9, ArgExpr::Call(20)), true),
        (m(11, local(1, "localCycle")), false),
        (m(12, local(0, "cycClient")), false),
        (m(13, member(local(0, "nsRepo"), "unk")), false),
        (m(14, member(local(0, "nsRepo"), "loop")), false),
        (m(15, ArgExpr::Unknown), false),
    ] {
        assert_eq!(check(s), want);
    }
}

#[path = "external_tests/bun.rs"]
mod bun;
#[path = "external_tests/bun_factories.rs"]
mod bun_factories;
