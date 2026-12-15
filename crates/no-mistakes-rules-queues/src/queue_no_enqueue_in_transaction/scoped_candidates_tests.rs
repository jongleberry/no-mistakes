use super::*;
use crate::call_graph::tests::{TestCallCandidate, TestCallSite, TestCallTarget, TestKnownTarget};
use crate::queue_no_enqueue_in_transaction::analyze::Context;
use crate::queue_no_enqueue_in_transaction::host::{TransactionFileFacts, TransactionRuleHost};
use crate::queue_no_enqueue_in_transaction::options::Options;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

struct EmptyHost;

impl TransactionRuleHost for EmptyHost {
    type Site = TestCallSite;

    fn call_sites_in_file(&self, _file: &Path) -> &[Self::Site] {
        &[]
    }

    fn clean_file_facts(&self, _file: &Path) -> Option<TransactionFileFacts<'_>> {
        None
    }

    fn resolve_import_file(&self, _from: &Path, _specifier: &str) -> Option<&Path> {
        None
    }
}

#[test]
fn ambiguous_publisher_and_report_cover_known_and_unknown_candidates() {
    let options: Options = serde_json::from_str(
        r#"{
            "beginTransactions": [{"module": "@sample/db", "export": "begin"}],
            "publishers": [{"module": "@sample/jobs", "export": "enqueue"}]
        }"#,
    )
    .unwrap();
    let targets = options.targets().unwrap();
    let host = EmptyHost;
    let ctx = Context {
        root: Path::new("/repo"),
        message_prefix: Some("Queue guard"),
        policy: Unanalyzable::Report,
        targets: &targets,
        host: &host,
    };
    let file = PathBuf::from("/repo/src/flow.ts");
    let env = FileEnv {
        ctx: &ctx,
        file: &file,
        file_facts: TransactionFileFacts {
            value_flow: Box::leak(Box::default()),
            imported_bindings: &[],
            exported_bindings: &[],
            star_reexport_specifiers: &[],
            callable_bindings: &[],
            callable_binding_declared_at: &[],
            callable_scope_ids: &[],
            exported_functions: &[],
            class_scopes: &[],
            builtin_receiver_calls: Box::leak(Box::default()),
            builtin_callback_calls: Box::leak(Box::default()),
            symbol_references: &[],
        },
        imports: FxHashMap::default(),
        calls_by_span: FxHashMap::default(),
        sites_by_key: FxHashMap::default(),
        single_uses: FxHashSet::default(),
        array_returns: FxHashSet::default(),
        builtin_construct_offsets: FxHashSet::default(),
        params: FxHashSet::default(),
        promise_settler_params: FxHashSet::default(),
        callback_params: FxHashSet::default(),
        publisher_typed_params: FxHashSet::default(),
        local_bindings: FxHashMap::default(),
        local_callables: FxHashMap::default(),
        structural_params: FxHashSet::default(),
        invalidated_locals: FxHashSet::default(),
        written_members: FxHashSet::default(),
        nested_member_writes: FxHashSet::default(),
        scoped_handle_calls: FxHashSet::default(),
    };
    let site_pub = TestCallSite::simple(
        file.clone(),
        5,
        20,
        "client.send",
        TestCallTarget::Alternatives {
            known: vec![TestCallCandidate {
                target: TestKnownTarget::ModuleExport {
                    specifier: "@sample/jobs".into(),
                    export_path: "enqueue".into(),
                    repository_target: None,
                    callable_id: None,
                },
                symbol_node: None,
            }],
            has_unknown: false,
        },
    );
    assert!(ambiguous_publisher(&env, &site_pub));
    let site_clean = TestCallSite::simple(
        file.clone(),
        8,
        40,
        "other",
        TestCallTarget::Alternatives {
            known: vec![TestCallCandidate {
                target: TestKnownTarget::ModuleExport {
                    specifier: "@sample/other".into(),
                    export_path: "log".into(),
                    repository_target: None,
                    callable_id: None,
                },
                symbol_node: None,
            }],
            has_unknown: false,
        },
    );
    assert!(!ambiguous_publisher(&env, &site_clean));

    let mut diagnostics = AnalysisDiagnostics::default();
    report(
        &env,
        &mut diagnostics,
        [
            (&site_pub, Some(("@sample/jobs".into(), "enqueue".into()))),
            (&site_clean, None),
        ]
        .into_iter(),
    );
    assert_eq!(diagnostics.findings.len(), 2);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("@sample/jobs#enqueue")
    );
    assert!(diagnostics.findings[0].message.starts_with("Queue guard: "));
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("unanalyzable")
    );
}
