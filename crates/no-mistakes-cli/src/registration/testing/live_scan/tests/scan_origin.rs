use super::super::enumerators::uses_glob_cwd;
use super::super::provenance::scan_origin;
use super::{classify, origin, PathAnchor, PathOrigin, Verdict, DEFAULT_FIXTURE_DIRS};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentValues, PathProvenance,
};
use no_mistakes_core::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use std::sync::Arc;

fn site(target: ResolvedCallTarget) -> ResolvedCallSite {
    ResolvedCallSite {
        file: "/repo/policy.mts".into(),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 7,
        invocation: InvocationKind::Call,
        source_callee: "globSync".into(),
        target,
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    }
}

fn facts(projected: PathOrigin, raw: PathOrigin) -> TsFileFacts {
    let mut facts = TsFileFacts::default();
    facts.module_bindings = Some(Arc::new(TypeScriptModuleFacts {
        call_arguments: Some(Arc::new(
            [(
                7,
                ArgumentValues {
                    values: Vec::new(),
                    spread_from: None,
                    path: Some(Arc::new(projected)),
                },
            )]
            .into_iter()
            .collect(),
        )),
        path_provenance: Some(Arc::new(PathProvenance {
            arg_paths: [(7, vec![(0, Arc::new(raw))])].into_iter().collect(),
            ..Default::default()
        })),
        ..Default::default()
    }));
    facts
}

#[test]
fn a_known_repository_function_cannot_use_glob_cwd_to_bound_its_root() {
    let owned = origin(PathAnchor::Temp, &[]);
    let live = origin(PathAnchor::Cwd, &["src"]);
    let facts = facts(owned.clone(), live.clone());
    let mut site = site(ResolvedCallTarget::RepositoryFunction {
        file: "/repo/helper.mts".into(),
        scope: "globSync".into(),
    });
    assert!(!site.has_unknown_target());
    assert!(!uses_glob_cwd(&site));
    assert_eq!(scan_origin(&facts, &site), Some(&live));
    assert!(matches!(
        classify(scan_origin(&facts, &site), DEFAULT_FIXTURE_DIRS),
        Verdict::Live(_)
    ));

    site.target = ResolvedCallTarget::ModuleExport {
        specifier: "node:fs".into(),
        export_path: "globSync".into(),
        repository_target: None,
        callable_id: None,
    };
    assert!(uses_glob_cwd(&site));
    assert_eq!(scan_origin(&facts, &site), Some(&owned));
    assert_eq!(
        classify(scan_origin(&facts, &site), DEFAULT_FIXTURE_DIRS),
        Verdict::Allowed
    );
}

#[test]
fn missing_prepared_path_provenance_keeps_recorded_argument_facts_unresolved() {
    let fixture = origin(PathAnchor::Relative, &["fixtures"]);
    let mut facts = facts(fixture.clone(), fixture.clone());
    let mut site = site(ResolvedCallTarget::ModuleExport {
        specifier: "node:fs".into(),
        export_path: "readdirSync".into(),
        repository_target: None,
        callable_id: None,
    });
    site.source_callee = "readdirSync".into();
    assert_eq!(scan_origin(&facts, &site), Some(&fixture));
    Arc::make_mut(facts.module_bindings.as_mut().unwrap()).path_provenance = None;
    assert!(
        no_mistakes_core::codebase::rules::call_policy::call_argument_values(&facts, site.offset)
            .is_some()
    );
    assert_eq!(scan_origin(&facts, &site), None);
    assert_eq!(
        classify(scan_origin(&facts, &site), DEFAULT_FIXTURE_DIRS),
        Verdict::Unresolved(
            "the path argument was not recorded (spread argument or unparsed module)"
        )
    );
}

#[test]
fn vite_globs_keep_module_relative_roots_without_honoring_cwd() {
    let module = origin(PathAnchor::Module, &["**", "*.test.mts"]);
    let relative = origin(PathAnchor::Relative, &["**", "*.test.mts"]);
    let facts = facts(module.clone(), relative);
    for callee in ["import.meta.glob", "import.meta.globEager"] {
        let mut site = site(ResolvedCallTarget::Global {
            name: callee.into(),
        });
        site.source_callee = callee.into();
        assert!(!uses_glob_cwd(&site), "{callee}");
        assert_eq!(scan_origin(&facts, &site), Some(&module), "{callee}");
        assert_eq!(
            classify(scan_origin(&facts, &site), DEFAULT_FIXTURE_DIRS),
            Verdict::Live("a path under the test module's directory"),
            "{callee}"
        );
    }
}

#[test]
fn target_emptiness_tracks_single_unknown_and_consumed_alternatives() {
    use no_mistakes_core::codebase::dependencies::graph::{
        KnownCallTarget, ResolvedCallAlternatives, ResolvedCallCandidate,
    };
    let unknown = site(ResolvedCallTarget::Unknown);
    assert!(unknown.targets().is_empty());
    let single = site(ResolvedCallTarget::Global { name: "one".into() });
    let mut targets = single.targets();
    assert!(!targets.is_empty());
    assert!(targets.next().is_some());
    assert!(targets.is_empty());
    let alternatives = site(ResolvedCallTarget::Alternatives(Arc::new(
        ResolvedCallAlternatives::new(
            ["one", "two"]
                .into_iter()
                .map(|name| ResolvedCallCandidate {
                    target: KnownCallTarget::Global { name: name.into() },
                    node: None,
                })
                .collect(),
            false,
        ),
    )));
    let mut targets = alternatives.targets();
    assert!(!targets.is_empty());
    assert!(targets.next().is_some());
    assert!(!targets.is_empty());
    assert!(targets.next().is_some());
    assert!(targets.is_empty());
}

#[test]
fn wildcard_asset_must_also_cover_literal_directory_reads() {
    use no_mistakes_core::codebase::dependencies::graph::{
        KnownCallTarget, ResolvedCallAlternatives, ResolvedCallCandidate,
    };
    #[derive(serde::Deserialize)]
    struct Fixture {
        targets: Vec<(String, String)>,
        path: Vec<String>,
    }
    let input: Fixture = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-no-live-repository-scan/unit-fixture/asset-targets.json"
    )))
    .unwrap();
    let targets = input
        .targets
        .into_iter()
        .map(|(specifier, export_path)| ResolvedCallCandidate {
            target: KnownCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                callable_id: None,
            },
            node: None,
        })
        .collect();
    let mut site = site(ResolvedCallTarget::Alternatives(
        ResolvedCallAlternatives::new(targets, false).into(),
    ));
    let path = origin(
        PathAnchor::Module,
        &input.path.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let facts = facts(path.clone(), path.clone());
    struct Files(TsFileFacts);
    impl no_mistakes_core::codebase::dependencies::graph::TsFactLookup for Files {
        fn get_ts_facts(&self, _: &std::path::Path) -> Option<&TsFileFacts> {
            Some(&self.0)
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/issue-6420");
    site.file = root.join("options.test.mjs");
    let options = super::super::config::Options {
        runtime_assets: vec![super::super::config::RuntimeAsset {
            root: input.path[0].clone(),
            reason: "shipped inputs".into(),
        }],
        ..Default::default()
    };
    let files = Files(facts);
    let mut paths = super::super::assets::AssetPaths::new(&root);
    paths.prepare(std::iter::once(&site), &files, &options);
    assert!(super::super::enumerators::is_glob(&site));
    assert!(!uses_glob_cwd(&site));
    assert!(!paths.covers(&path, &site, Some(&files.0), &options.runtime_assets));
    site.target = ResolvedCallTarget::ModuleExport {
        specifier: "node:fs".into(),
        export_path: "globSync".into(),
        repository_target: None,
        callable_id: None,
    };
    assert!(paths.covers(&path, &site, Some(&files.0), &options.runtime_assets));
}
