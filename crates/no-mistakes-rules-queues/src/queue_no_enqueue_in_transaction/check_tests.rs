use super::{check, TransactionApplication, TransactionFileFacts, TransactionRuleHost};
use crate::call_graph::tests::{TestCallSite, TestCallTarget};
use crate::queue_no_enqueue_in_transaction::options::Options;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_ts_facts::extract::{
    CallableId, ExportedBinding, FunctionCall, ImportedBinding, ImportedBindingKind,
    InvocationKind, ValueCall, ValueExpression, ValueFlowFacts,
};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct MapHost {
    sites: HashMap<PathBuf, Vec<TestCallSite>>,
    facts: HashMap<PathBuf, OwnedFacts>,
    imports: HashMap<(PathBuf, String), PathBuf>,
}

#[derive(Default)]
struct OwnedFacts {
    value_flow: ValueFlowFacts,
    imported_bindings: Vec<ImportedBinding>,
    exported_bindings: Vec<ExportedBinding>,
    star_reexport_specifiers: Vec<String>,
    callable_bindings: Vec<(usize, String, CallableId)>,
    callable_binding_declared_at: Vec<(usize, String, u32)>,
    callable_scope_ids: Vec<(CallableId, String)>,
    exported_functions: Vec<String>,
    class_scopes: Vec<String>,
    builtin_receiver_calls: FxHashSet<u32>,
    builtin_callback_calls: FxHashMap<(u32, u32), Option<&'static [usize]>>,
    symbol_references: Vec<FunctionCall>,
}

impl TransactionRuleHost for MapHost {
    type Site = TestCallSite;

    fn call_sites_in_file(&self, file: &Path) -> &[Self::Site] {
        self.sites.get(file).map_or(&[], Vec::as_slice)
    }

    fn clean_file_facts(&self, file: &Path) -> Option<TransactionFileFacts<'_>> {
        self.facts.get(file).map(|f| TransactionFileFacts {
            value_flow: &f.value_flow,
            imported_bindings: &f.imported_bindings,
            exported_bindings: &f.exported_bindings,
            star_reexport_specifiers: &f.star_reexport_specifiers,
            callable_bindings: &f.callable_bindings,
            callable_binding_declared_at: &f.callable_binding_declared_at,
            callable_scope_ids: &f.callable_scope_ids,
            exported_functions: &f.exported_functions,
            class_scopes: &f.class_scopes,
            builtin_receiver_calls: &f.builtin_receiver_calls,
            builtin_callback_calls: &f.builtin_callback_calls,
            symbol_references: &f.symbol_references,
        })
    }

    fn resolve_import_file(&self, from: &Path, specifier: &str) -> Option<&Path> {
        self.imports
            .get(&(from.to_path_buf(), specifier.to_owned()))
            .map(PathBuf::as_path)
    }
}

#[test]
fn check_detects_direct_and_reexported_publish_inside_transaction_callback() {
    let root = Path::new("/repo");
    let file = root.join("src/receipt.ts");
    let barrel = root.join("src/jobs.ts");

    let mut flow = ValueFlowFacts::default();
    flow.calls.push(std::sync::Arc::new(ValueCall {
        offset: 10,
        end: 60,
        context: None,
        source_callee: "tx".into(),
        callee: ValueExpression::Named {
            name: "tx".into(),
            scope: Some(0),
            offset: 10,
            context: None,
        },
        arguments: vec![ValueExpression::Callable(CallableId(1))].into(),
        last_argument_literal: false,
        spread_at: None,
        bound: false,
        once: false,
        repeated: false,
    }));
    flow.calls.push(std::sync::Arc::new(ValueCall {
        offset: 30,
        end: 50,
        context: Some(CallableId(1)),
        source_callee: "publish".into(),
        callee: ValueExpression::Named {
            name: "publish".into(),
            scope: Some(0),
            offset: 30,
            context: Some(CallableId(1)),
        },
        arguments: Vec::new().into(),
        last_argument_literal: false,
        spread_at: None,
        bound: false,
        once: false,
        repeated: false,
    }));

    let mut file_facts = OwnedFacts {
        value_flow: flow,
        imported_bindings: vec![
            ImportedBinding {
                local: "tx".into(),
                imported: "transaction".into(),
                specifier: "@sample/db".into(),
                kind: ImportedBindingKind::Named,
                is_type_only: false,
            },
            ImportedBinding {
                local: "publish".into(),
                imported: "enqueue".into(),
                specifier: "./jobs".into(),
                kind: ImportedBindingKind::Named,
                is_type_only: false,
            },
        ],
        ..Default::default()
    };
    file_facts.exported_functions.push("unused".into());

    let barrel_facts = OwnedFacts {
        exported_bindings: vec![ExportedBinding {
            exported: "enqueue".into(),
            local: "enqueue".into(),
            specifier: Some("@sample/jobs".into()),
        }],
        ..Default::default()
    };

    let sites = vec![
        TestCallSite::simple(
            file.clone(),
            2,
            10,
            "tx",
            TestCallTarget::ModuleExport {
                specifier: "@sample/db".into(),
                export_path: "transaction".into(),
                repository_target: None,
                callable_id: None,
            },
        ),
        TestCallSite {
            caller_id: Some(CallableId(1)),
            invocation: InvocationKind::Call,
            ..TestCallSite::simple(
                file.clone(),
                3,
                30,
                "publish",
                TestCallTarget::ModuleExport {
                    specifier: "./jobs".into(),
                    export_path: "enqueue".into(),
                    repository_target: None,
                    callable_id: None,
                },
            )
        },
    ];

    let host = MapHost {
        sites: HashMap::from([(file.clone(), sites)]),
        facts: HashMap::from([(file.clone(), file_facts), (barrel.clone(), barrel_facts)]),
        imports: HashMap::from([((file.clone(), "./jobs".into()), barrel)]),
    };

    let options: Options = serde_json::from_str(
        r#"{
            "transactions": [{"module": "@sample/db", "export": "transaction", "callbackArgument": 0}],
            "publishers": [{"module": "@sample/jobs", "export": "enqueue"}]
        }"#,
    )
    .unwrap();
    let app = TransactionApplication {
        message_prefix: None,
        policy: Unanalyzable::Report,
        targets: options.targets().unwrap(),
        files: vec![file],
    };

    let diagnostics = check(root, &[app], &host);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].file, "src/receipt.ts");
    assert_eq!(diagnostics.findings[0].line, 3);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("@sample/jobs#enqueue")
    );
}
