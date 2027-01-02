use super::{
    package_name, package_root_for_specifier, project_relative_scoped_facts, PendingRelativeCall,
    PendingRelativeScope, PendingRelativeSpan, RelativeScopedCandidate,
};
use crate::{
    extract_embedded_sql_from_source, EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
};
use no_mistakes_ts_analysis::ts_resolver::normalize_path;
use no_mistakes_ts_analysis::workspace_resolution::{
    IndexedWorkspaceMap, WorkspaceMap, WorkspacePackage,
};
use std::path::{Path, PathBuf};

mod consumer_escapes;

fn call(sql: &str) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        sql_text: Some(sql.to_string()),
        callee: "tx".to_string(),
        ..EmbeddedSqlCall::default()
    }
}

fn candidate(
    specifier: &str,
    name: &str,
    factory: bool,
    type_import: bool,
) -> RelativeScopedCandidate {
    RelativeScopedCandidate {
        specifier: specifier.to_string(),
        imported_name: name.to_string(),
        local_name: name.to_string(),
        factory,
        type_import,
    }
}

fn facts(calls: Vec<EmbeddedSqlCall>, pending: PendingRelativeScope) -> EmbeddedSqlFileFacts {
    EmbeddedSqlFileFacts {
        sql_outputs: None,
        lock_helper_summaries: Default::default(),
        imported_lock_helpers: Vec::new(),
        inventory_helpers: Default::default(),
        inventory_helper_invocations: Vec::new(),
        inventory_helper_calls: Vec::new(),
        transaction_callbacks: Default::default(),
        path: PathBuf::from("file.ts"),
        executor_bindings: Vec::new(),
        call_spans: vec![(0, 0); calls.len()],
        forwarded_sql_slots: Default::default(),
        exported_helpers: Default::default(),
        exported_programs: Default::default(),
        silent_functions: Default::default(),
        function_return_fragments: Default::default(),
        exported_constants: Default::default(),
        exported_const_records: Default::default(),
        imported_record_escapes: Vec::new(),
        static_fragments: Default::default(),
        pending_imported: Vec::new(),
        imported_call_lines: Default::default(),
        source_comment_spans: Vec::new(),
        rust: None,
        rust_sql_executions: Vec::new(),
        calls,
        fragments: Vec::new(),
        fragment_variants: Vec::new(),
        fragment_sites: Vec::new(),
        call_fragments: Default::default(),
        runtime_loop_appends: Vec::new(),
        param_append_fragments: Vec::new(),
        matched_factory_names: Vec::new(),
        matched_type_names: Vec::new(),
        pending_relative: pending,
        undeclared_executor_types: Vec::new(),
        unproven_member_queries: Vec::new(),
        postgres_rule_ids: Vec::new(),
        record_unproven_spans: true,
        object_queries: Default::default(),
        query_starts: Default::default(),
        ratchet_unproven: None,
        explain_write_rollback: Vec::new(),
        composed_builders: Vec::new(),
        unread_executor_lines: Vec::new(),
    }
}

fn sqls(facts: &EmbeddedSqlFileFacts) -> Vec<String> {
    facts
        .calls
        .iter()
        .filter_map(|call| call.sql_text.clone())
        .collect()
}

fn project(facts: &mut EmbeddedSqlFileFacts, root: Option<&Path>, resolved: Option<PathBuf>) {
    project_relative_scoped_facts(facts, root, |_| resolved.clone());
}

fn embedded_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

fn scoped(specifier: &str) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured(specifier, &[])
        .with_scoped_executors(&["openTransaction".into()], &["TxExecutor".into()])
}

fn extract(name: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlFileFacts {
    let path = embedded_fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(&path, &source, options)
}

fn bodies(facts: &EmbeddedSqlFileFacts) -> Vec<String> {
    facts
        .calls
        .iter()
        .filter_map(|call| call.sql_text.as_deref())
        .map(|sql| sql.trim_start_matches("SELECT id FROM ").to_string())
        .collect()
}

fn fixture_root() -> PathBuf {
    normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-lock-ordering/fixture/fail-scoped-relative-executors",
    ))
}

fn workspace(root: &Path) -> IndexedWorkspaceMap {
    let packages = ["db", "other"]
        .into_iter()
        .map(|name| {
            let dir = root.join("packages").join(name);
            let manifest = std::fs::read_to_string(dir.join("package.json")).unwrap();
            let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
            WorkspacePackage {
                name: manifest["name"].as_str().unwrap().to_owned(),
                dir,
                entry: None,
                exports: None,
                imports: None,
            }
        })
        .collect();
    IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(packages),
        Default::default(),
        Default::default(),
    )
}

#[test]
fn excluded_profile_drops_relative_member_spans() {
    let pending = PendingRelativeScope {
        candidates: vec![candidate("./tx", "openTransaction", true, false)],
        calls: vec![PendingRelativeCall {
            seq: 1,
            owners: vec![0],
            call: call("SELECT id FROM users"),
        }],
        diagnostic_member_queries: std::collections::BTreeMap::from([(
            1,
            crate::embedded::UnprovenMemberQuery {
                reason: None,
                span: (4, 12),
                line: 1,
                receiver: "db".into(),
                recovered_sql: Vec::new(),
                ratchet_only: false,
                suppressed: false,
            },
        )]),
        call_spans: std::collections::BTreeMap::from([(1, (4, 12))]),
        ..PendingRelativeScope::default()
    };
    let mut kept = facts(Vec::new(), pending.clone());
    kept.ratchet_unproven = Some(Vec::new());
    project(&mut kept, None, None);
    assert_eq!(kept.unproven_member_queries[0].span, (4, 12));
    assert_eq!(kept.ratchet_unproven.unwrap()[0].span, (4, 12));
    let mut dropped = facts(Vec::new(), pending);
    dropped.record_unproven_spans = false;
    dropped.ratchet_unproven = Some(Vec::new());
    project(&mut dropped, None, None);
    assert!(dropped.unproven_member_queries.is_empty());
    assert!(dropped.ratchet_unproven.unwrap().is_empty());
}

mod part1;
mod part2;
mod part3;
