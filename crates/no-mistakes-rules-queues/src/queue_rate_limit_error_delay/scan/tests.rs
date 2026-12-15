use super::{scan, ScanApplication};
use crate::call_graph::tests::{TestCallCandidate, TestCallSite, TestCallTarget, TestKnownTarget};
use crate::call_graph::CallSiteView;
use crate::queue_rate_limit_error_delay::host::{RateLimitDelayHost, RateLimitFileFacts};
use crate::queue_rate_limit_error_delay::matching::{classify, SiteTargetClassification};
use crate::queue_rate_limit_error_delay::options::{DelaySpec, Target};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_ts_facts::extract::{ImportedBinding, InvocationKind};
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::module_facts::arguments::{ArgumentValue, ArgumentValues};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct TestRateLimitHost {
    sites: Vec<TestCallSite>,
    facts: HashMap<PathBuf, OwnedFacts>,
    resolved_files: BTreeMap<String, BTreeSet<PathBuf>>,
}

#[derive(Default)]
struct OwnedFacts {
    parse_error: Option<String>,
    operational_error: Option<String>,
    fatal_parse_error: bool,
    imported_bindings: Vec<ImportedBinding>,
    module_bindings: Option<Arc<TypeScriptModuleFacts>>,
}

impl RateLimitDelayHost for TestRateLimitHost {
    type Site = TestCallSite;

    fn resolved_call_sites(&self) -> &[Self::Site] {
        &self.sites
    }

    fn file_facts(&self, file: &Path) -> Option<RateLimitFileFacts<'_>> {
        self.facts.get(file).map(|f| RateLimitFileFacts {
            parse_error: f.parse_error.as_deref(),
            operational_error: f.operational_error.as_deref(),
            fatal_parse_error: f.fatal_parse_error,
            imported_bindings: &f.imported_bindings,
            module_bindings: f.module_bindings.as_deref(),
        })
    }

    fn classify_site_targets<'a>(
        &self,
        targets: &'a [Target],
        site: &Self::Site,
    ) -> SiteTargetClassification<'a> {
        classify(targets, site.targets(), |target, candidate| {
            let direct = matches!(
                candidate.target,
                crate::call_graph::KnownTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } if specifier == target.module && export_path == target.export
            );
            direct
                || self
                    .resolved_files
                    .get(&target.module)
                    .is_some_and(|files| {
                        matches!(
                            candidate.target,
                            crate::call_graph::KnownTargetRef::ModuleExport {
                                export_path,
                                repository_target: Some((file, _)),
                                ..
                            } if export_path == target.export && files.contains(file)
                        )
                    })
        })
    }
}

fn instance_target(prop: &str) -> Target {
    Target {
        module: "glide-mq".to_string(),
        export: "Worker.RateLimitError".to_string(),
        delay: DelaySpec::InstanceProperty(prop.to_string()),
    }
}

fn export_candidate(file: &str) -> TestKnownTarget {
    TestKnownTarget::ModuleExport {
        specifier: "./resolved".into(),
        export_path: "Worker.RateLimitError".into(),
        repository_target: Some((PathBuf::from(file), "Worker.RateLimitError".into())),
        callable_id: None,
    }
}

fn other_candidate() -> TestKnownTarget {
    TestKnownTarget::ModuleExport {
        specifier: "./other".into(),
        export_path: "Other".into(),
        repository_target: Some((PathBuf::from("/repo/src/other.ts"), "Other".into())),
        callable_id: None,
    }
}

fn alt_site(targets: Vec<TestKnownTarget>) -> TestCallSite {
    let known = targets
        .into_iter()
        .map(|target| TestCallCandidate {
            target,
            symbol_node: None,
        })
        .collect();
    TestCallSite {
        invocation: InvocationKind::Construct,
        ..TestCallSite::simple(
            PathBuf::from("/repo/src/caller.ts"),
            4,
            0,
            "RateLimitError",
            TestCallTarget::Alternatives {
                known,
                has_unknown: false,
            },
        )
    }
}

#[test]
fn mixed_candidates_are_neither_a_full_match_nor_a_miss() {
    let host = TestRateLimitHost {
        sites: Vec::new(),
        facts: HashMap::new(),
        resolved_files: BTreeMap::from([(
            "glide-mq".to_string(),
            BTreeSet::from([
                PathBuf::from("/repo/src/glide-mq.ts"),
                PathBuf::from("/repo/src/also-glide.ts"),
            ]),
        )]),
    };
    let targets = [instance_target("delayMs")];
    let check_candidates = |candidates| {
        let result = host.classify_site_targets(&targets, &alt_site(candidates));
        (result.matched.len(), result.has_unconfigured)
    };
    assert_eq!(
        check_candidates(vec![
            export_candidate("/repo/src/glide-mq.ts"),
            export_candidate("/repo/src/also-glide.ts"),
        ]),
        (1, false)
    );
    assert_eq!(check_candidates(vec![other_candidate()]), (0, true));
    assert_eq!(
        check_candidates(vec![
            export_candidate("/repo/src/glide-mq.ts"),
            other_candidate()
        ]),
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

    let mk_export = |export_path: &str| TestKnownTarget::ModuleExport {
        specifier: "glide-mq".into(),
        export_path: export_path.into(),
        repository_target: None,
        callable_id: None,
    };
    let mk_site = |line: u32, offset: u32, known: Vec<TestKnownTarget>, has_unknown: bool| {
        let known = known
            .into_iter()
            .map(|target| TestCallCandidate {
                target,
                symbol_node: None,
            })
            .collect();
        TestCallSite {
            invocation: InvocationKind::Construct,
            ..TestCallSite::simple(
                PathBuf::from("/repo/src/caller.ts"),
                line,
                offset,
                "Ctor",
                TestCallTarget::Alternatives { known, has_unknown },
            )
        }
    };

    let site_two = mk_site(
        10,
        100,
        vec![
            mk_export("Worker.RateLimitError"),
            mk_export("BroadcastWorker.RateLimitError"),
        ],
        false,
    );
    let site_mixed = mk_site(
        20,
        200,
        vec![mk_export("Worker.RateLimitError"), other_candidate()],
        false,
    );
    let site_unknown_bad = mk_site(30, 300, vec![mk_export("Worker.RateLimitError")], true);
    let site_unknown_ok = mk_site(40, 400, vec![mk_export("GroupRateLimitError")], true);

    let mut call_arguments_map = FxHashMap::default();
    for offset in [100u32, 200, 300] {
        call_arguments_map.insert(
            offset,
            ArgumentValues {
                values: Vec::new(),
                spread_from: None,
                path: None,
            },
        );
    }
    call_arguments_map.insert(
        400,
        ArgumentValues {
            values: vec![ArgumentValue::Scalar(serde_json::json!(5000))],
            spread_from: None,
            path: None,
        },
    );
    let module = TypeScriptModuleFacts {
        call_arguments: Some(Arc::new(call_arguments_map)),
        ..TypeScriptModuleFacts::default()
    };
    let caller = PathBuf::from("/repo/src/caller.ts");
    let broken = PathBuf::from("/repo/src/broken.ts");
    let host = TestRateLimitHost {
        sites: vec![site_two, site_mixed, site_unknown_bad, site_unknown_ok],
        facts: HashMap::from([
            (
                caller.clone(),
                OwnedFacts {
                    module_bindings: Some(Arc::new(module)),
                    ..Default::default()
                },
            ),
            (
                broken.clone(),
                OwnedFacts {
                    parse_error: Some("unexpected token".into()),
                    ..Default::default()
                },
            ),
        ]),
        resolved_files: BTreeMap::new(),
    };

    let classified = host.classify_site_targets(&targets, &host.sites[0]);
    assert_eq!(classified.matched.len(), 2);
    assert!(!classified.has_unconfigured);

    let selected = HashSet::from([caller, broken]);
    let diagnostics = scan(
        &ScanApplication {
            root: Path::new("/repo"),
            message_prefix: None,
            policy: Unanalyzable::Report,
            targets: &targets,
            selected_files: &selected,
        },
        &host,
    );

    assert!(diagnostics.advisories.is_empty());
    let line_10: Vec<_> = diagnostics
        .findings
        .iter()
        .filter(|f| f.line == 10)
        .collect();
    assert_eq!(line_10.len(), 2, "both targets judged: {line_10:?}");
    assert!(line_10
        .iter()
        .all(|f| f.target.as_deref() != Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|f| f.line == 20 && f.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|f| f.line == 30 && f.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|f| f.file == "src/broken.ts" && f.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics.findings.iter().all(|f| f.line != 40));
}
