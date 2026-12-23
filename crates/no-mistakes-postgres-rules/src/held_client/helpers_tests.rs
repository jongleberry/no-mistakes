use super::helpers::HelperResolver;
use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, FileId, FileProjection, ImportKind,
    ProjectProjection,
};
use super::options::{compile_options, Options, TransactionHelperOption};
use super::tests::{test_alias, test_exp as exp, test_imp, test_local};
use rustc_hash::FxHashMap;

fn imp(spec: &str, imported: &str, target_file: Option<FileId>) -> super::model::ImportBinding {
    test_imp(spec, imported, ImportKind::Named, target_file)
}

fn alias(name: &str, target: ArgExpr) -> super::model::LocalAlias {
    test_alias(0, name, target)
}

fn dummy_site(target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset: 1,
        end: 0,
        awaited: false,
        callback_join: false,
        source_callee: "tx".to_owned(),
        callee_expr: ArgExpr::Unknown,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target,
    }
}

fn f_exports(path: &str, exports: Vec<super::model::ExportBinding>) -> FileProjection {
    FileProjection {
        path: path.to_owned(),
        exports,
        ..Default::default()
    }
}

fn f_stars(path: &str, star_reexports: Vec<FileId>) -> FileProjection {
    FileProjection {
        path: path.to_owned(),
        star_reexports,
        ..Default::default()
    }
}

#[test]
fn helper_resolver_handles_reexports_stars_packages_aliases_and_cycles() {
    let (f_impl, f_barrel, f_pkg_wrap, f_other, f_cycle, f_caller) = (
        FileId(0),
        FileId(1),
        FileId(2),
        FileId(5),
        FileId(6),
        FileId(7),
    );
    let impl_callables = FxHashMap::from_iter([("runTx".to_owned(), 10)]);
    let impl_imports = FxHashMap::from_iter([
        ("pkgTx".to_owned(), imp("@acme/tx", "withTx", None)),
        ("relMiss".to_owned(), imp("./missing", "x", None)),
        ("hopTx".to_owned(), imp("./other", "otherTx", Some(f_other))),
    ]);
    let other_callables = FxHashMap::from_iter([("otherTx".to_owned(), 20)]);
    let caller_imports = FxHashMap::from_iter([
        ("barrelTx".to_owned(), imp("./barrel", "tx", Some(f_barrel))),
        (
            "pkgWrap".to_owned(),
            imp("./pkg_wrap", "wrap", Some(f_pkg_wrap)),
        ),
    ]);

    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/impl.ts".to_owned(),
                module_callables: impl_callables,
                imports: impl_imports,
                local_aliases: vec![
                    alias("aliasCall", ArgExpr::Callable(11)),
                    alias("aliasLocal", test_local(0, "runTx")),
                    alias("aliasCycle", test_local(0, "aliasCycle")),
                    alias("aliasUnknown", ArgExpr::Unknown),
                ],
                exports: vec![
                    exp("tx", "runTx", None, None),
                    exp("aliasCall", "aliasCall", None, None),
                    exp("aliasLocal", "aliasLocal", None, None),
                    exp("aliasCycle", "aliasCycle", None, None),
                    exp("aliasUnknown", "aliasUnknown", None, None),
                    exp("pkgImport", "pkgTx", None, None),
                    exp("relMiss", "relMiss", None, None),
                    exp("hopTx", "hopTx", None, None),
                    exp("relReexp", "x", None, Some("./unresolved")),
                ],
                ..Default::default()
            },
            f_exports(
                "src/barrel.ts",
                vec![exp("tx", "tx", Some(f_impl), Some("./impl"))],
            ),
            f_exports(
                "src/pkg_wrap.ts",
                vec![exp("wrap", "withTx", None, Some("@acme/tx"))],
            ),
            f_stars("src/star.ts", vec![f_impl]),
            f_stars("src/ambig.ts", vec![f_impl, f_other]),
            FileProjection {
                path: "src/other.ts".to_owned(),
                module_callables: other_callables,
                exports: vec![
                    exp("tx", "otherTx", None, None),
                    exp("otherTx", "otherTx", None, None),
                ],
                ..Default::default()
            },
            f_exports(
                "src/cycle.ts",
                vec![exp("loop", "loop", Some(f_cycle), Some("./cycle"))],
            ),
            FileProjection {
                path: "src/caller.ts".to_owned(),
                imports: caller_imports,
                ..Default::default()
            },
        ],
    };

    let compiled = compile_options(&Options {
        transaction_helpers: [
            ("src/barrel.ts", "tx"),
            ("src/pkg_wrap.ts", "wrap"),
            ("src/star.ts", "aliasCall"),
            ("src/star.ts", "aliasLocal"),
            ("src/star.ts", "aliasCycle"),
            ("src/star.ts", "aliasUnknown"),
            ("src/star.ts", "pkgImport"),
            ("src/star.ts", "relMiss"),
            ("src/star.ts", "hopTx"),
            ("src/star.ts", "relReexp"),
            ("src/star.ts", "default"),
            ("src/ambig.ts", "tx"),
            ("src/cycle.ts", "loop"),
            ("@pkg/direct", "withTx"),
        ]
        .into_iter()
        .map(|(m, e)| TransactionHelperOption {
            module: m.to_owned(),
            export: e.to_owned(),
            pool_argument: Some(0),
            callback_argument: 1,
        })
        .collect(),
        extra_modules: vec![],
        ..Default::default()
    })
    .unwrap();
    let resolver = HelperResolver::build(&project, &compiled);
    let hit = |t| {
        resolver
            .resolve(&project, f_caller, &dummy_site(t))
            .is_some()
    };
    let repo_call =
        |file, callable_id, spec: Option<&str>, exp_p: Option<&str>| CallTarget::RepoCallable {
            callee: CallableKey { file, callable_id },
            specifier: spec.map(str::to_owned),
            export_path: exp_p.map(str::to_owned),
            target_export: None,
        };
    let pkg_call = |spec: &str, exp_p: &str| CallTarget::PackageExport {
        specifier: spec.to_owned(),
        export_path: exp_p.to_owned(),
    };

    assert!(hit(repo_call(f_impl, 10, None, None)));
    assert!(hit(repo_call(
        f_caller,
        99,
        Some("@pkg/direct"),
        Some("withTx")
    )));
    assert!(hit(pkg_call("@pkg/direct", "withTx")));
    assert!(hit(pkg_call("./barrel", "tx")));
    assert!(hit(pkg_call("./pkg_wrap", "wrap")));
    assert!(!hit(CallTarget::Unknown));
}
