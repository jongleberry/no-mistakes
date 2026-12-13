use super::super::matching::classify_site_targets;
use super::super::options::{DelaySpec, Target};
use super::super::scan::{scan, ScanInput};
use super::instance_target;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::codebase::dependencies::graph::{
    KnownCallTarget, ResolvedCallAlternatives, ResolvedCallCandidate, ResolvedCallSite,
    ResolvedCallTarget,
};
use crate::codebase::rules::no_single_enqueue_in_loop::modules::ResolvedModules;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, ArgumentValues};
use crate::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use crate::config::v2::schema::RuleDef;
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

fn export(file: &str) -> KnownCallTarget {
    KnownCallTarget::ModuleExport {
        specifier: "./resolved".into(),
        export_path: "Worker.RateLimitError".into(),
        repository_target: Some((PathBuf::from(file), "Worker.RateLimitError".into())),
        callable_id: None,
    }
}

fn other() -> KnownCallTarget {
    KnownCallTarget::ModuleExport {
        specifier: "./other".into(),
        export_path: "Other".into(),
        repository_target: Some((PathBuf::from("/repo/src/other.ts"), "Other".into())),
        callable_id: None,
    }
}

fn site(targets: Vec<KnownCallTarget>) -> ResolvedCallSite {
    let known = targets
        .into_iter()
        .map(|target| ResolvedCallCandidate { target, node: None })
        .collect();
    ResolvedCallSite {
        file: PathBuf::from("/repo/src/caller.ts"),
        caller: None,
        caller_id: None,
        line: 4,
        offset: 0,
        invocation: InvocationKind::Construct,
        source_callee: "RateLimitError".into(),
        target: ResolvedCallTarget::Alternatives(Arc::new(ResolvedCallAlternatives::new(
            known, false,
        ))),
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    }
}

#[test]
fn mixed_candidates_are_neither_a_full_match_nor_a_miss() {
    let graph = from_raw_maps(PathBuf::from("/repo"), HashMap::new(), HashMap::new());
    let resolved = ResolvedModules {
        files: BTreeMap::from([(
            "glide-mq".to_string(),
            BTreeSet::from([
                PathBuf::from("/repo/src/glide-mq.ts"),
                PathBuf::from("/repo/src/also-glide.ts"),
            ]),
        )]),
        ..Default::default()
    };
    let targets = [instance_target("delayMs")];
    let classify = |candidates| {
        let result = classify_site_targets(&graph, &targets, &site(candidates), &resolved);
        (result.matched.len(), result.has_unconfigured)
    };
    assert_eq!(
        classify(vec![
            export("/repo/src/glide-mq.ts"),
            export("/repo/src/also-glide.ts"),
        ]),
        (1, false)
    );
    assert_eq!(classify(vec![other()]), (0, true));
    assert_eq!(
        classify(vec![export("/repo/src/glide-mq.ts"), other()]),
        (1, true)
    );
}

#[test]
fn multi_target_and_unknown_alternatives_are_judged_accurately() {
    let target_a = instance_target("delayMs");
    let target_b = Target {
        module: "glide-mq".into(),
        export: "BroadcastWorker.RateLimitError".into(),
        delay: DelaySpec::InstanceProperty("delayMs".into()),
    };
    let target_group = Target {
        module: "glide-mq".into(),
        export: "GroupRateLimitError".into(),
        delay: DelaySpec::Argument {
            index: 0,
            property: None,
        },
    };
    let targets = vec![target_a, target_b, target_group];

    let mk_export = |export_path: &str| KnownCallTarget::ModuleExport {
        specifier: "glide-mq".into(),
        export_path: export_path.into(),
        repository_target: None,
        callable_id: None,
    };
    let mk_site = |line: u32, offset: u32, known: Vec<KnownCallTarget>, has_unknown: bool| {
        ResolvedCallSite {
            file: PathBuf::from("/repo/src/caller.ts"),
            caller: None,
            caller_id: None,
            line,
            offset,
            invocation: InvocationKind::Construct,
            source_callee: "Ctor".into(),
            target: ResolvedCallTarget::Alternatives(Arc::new(ResolvedCallAlternatives::new(
                known
                    .into_iter()
                    .map(|target| ResolvedCallCandidate { target, node: None })
                    .collect(),
                has_unknown,
            ))),
            alternatives: Vec::new(),
            returned_from: Vec::new(),
            typed_from: Vec::new(),
            returned_member_from: Vec::new(),
            target_node: None,
        }
    };

    // Site 1: two configured targets (A | B) with missing delay -> two Missing findings, not mixed.
    let site_two_configured = mk_site(
        10,
        100,
        vec![
            mk_export("Worker.RateLimitError"),
            mk_export("BroadcastWorker.RateLimitError"),
        ],
        false,
    );
    // Site 2: configured target + unconfigured target -> mixed/unanalyzable.
    let site_mixed = mk_site(20, 200, vec![mk_export("Worker.RateLimitError"), other()], false);
    // Site 3: configured target + unknown alternative, missing delay -> unanalyzable under report.
    let site_known_plus_unknown_bad =
        mk_site(30, 300, vec![mk_export("Worker.RateLimitError")], true);
    // Site 4: configured target + unknown alternative, valid delay -> clean.
    let site_known_plus_unknown_ok =
        mk_site(40, 400, vec![mk_export("GroupRateLimitError")], true);

    let graph = from_raw_maps(PathBuf::from("/repo"), HashMap::new(), HashMap::new());
    let classified = classify_site_targets(
        &graph,
        &targets,
        &site_two_configured,
        &ResolvedModules::default(),
    );
    assert_eq!(classified.matched.len(), 2);
    assert!(!classified.has_unconfigured);

    let graph = graph.with_sorted_call_sites(vec![
        site_two_configured,
        site_mixed,
        site_known_plus_unknown_bad,
        site_known_plus_unknown_ok,
    ]);

    let mut call_arguments = crate::fx::FxHashMap::default();
    for offset in [100u32, 200, 300] {
        call_arguments.insert(
            offset,
            ArgumentValues {
                values: Vec::new(),
                spread_from: None,
                path: None,
            },
        );
    }
    call_arguments.insert(
        400,
        ArgumentValues {
            values: vec![ArgumentValue::Scalar(serde_json::json!(5000))],
            spread_from: None,
            path: None,
        },
    );
    let module = TypeScriptModuleFacts {
        call_arguments: Some(Arc::new(call_arguments)),
        ..TypeScriptModuleFacts::default()
    };
    let caller = PathBuf::from("/repo/src/caller.ts");
    let ts_facts = TsFileFacts {
        module_bindings: Some(Arc::new(module)),
        ..TsFileFacts::default()
    };
    let mut facts = CheckFactMap::default();
    facts.files.push(caller.clone());
    facts.ts.insert(
        caller,
        Arc::new(CheckFileFacts {
            ts: Arc::new(ts_facts),
            ..Default::default()
        }),
    );
    let config: NoMistakesConfig = serde_yaml::from_str("version: 2\n").unwrap();
    let application: RuleDef = serde_yaml::from_str(
        "rule: queue-rate-limit-error-delay\nscope: repository\n",
    )
    .unwrap();

    let diagnostics = scan(&ScanInput {
        root: PathBuf::from("/repo").as_path(),
        config: &config,
        application: &application,
        policy: Unanalyzable::Report,
        targets: &targets,
        graph: &graph,
        facts: &facts,
        resolved: &ResolvedModules::default(),
    })
    .unwrap();

    assert!(diagnostics.advisories.is_empty());
    let line_10: Vec<_> = diagnostics
        .findings
        .iter()
        .filter(|f| f.line == 10)
        .collect();
    assert_eq!(line_10.len(), 2, "both configured targets judged: {line_10:?}");
    assert!(line_10.iter().all(|f| f.target.as_deref() != Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|f| f.line == 20 && f.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|f| f.line == 30 && f.target.as_deref() == Some("unanalyzable")));
    assert!(
        diagnostics.findings.iter().all(|f| f.line != 40),
        "valid delay stays clean: {:?}",
        diagnostics.findings
    );
}
