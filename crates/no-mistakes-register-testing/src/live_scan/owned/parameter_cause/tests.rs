use super::super::cause::CauseKind;
use super::super::coverage::{assemble, blank, call_site, empty_graph, NoFacts};
use super::super::escapes::Escapes;
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentText, PathAnchor, PathOrigin, PathProvenance,
};
use no_mistakes_core::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use no_mistakes_core::fx::FxHashMap;
use std::path::PathBuf;
use std::sync::Arc;

fn parameter_origin(owner: u32) -> PathOrigin {
    PathOrigin {
        anchor: PathAnchor::Unknown,
        segments: Vec::new(),
        dynamic: false,
        env: None,
        env_diagnostic: None,
        captured_getter: None,
        getter: None,
        root_tails: Vec::new(),
        ambiguous_segments: false,
        unsafe_glob_segments: false,
        unsafe_node_glob_segments: false,
        inexact_components: false,
        known_join_suffix: 0,
        glob_cwd_len: None,
        parameter_parent: false,
        glob_array_pattern:
            no_mistakes_core::codebase::ts_source::module_facts::arguments::GlobArrayPattern::None,
        captured_env: None,
        param: Some(0),
        param_member: None,
        param_owner: Some(owner),
        owner_line: Some(3),
        reassigned_at: None,
        ..PathOrigin::unknown()
    }
}

#[test]
fn an_escaped_caller_blocks_a_proven_parameter() {
    let enumerator = NodeId::callable("/repo/src/fn.mts", "enumerate", CallableId(11));
    let enum_file = enumerator.as_file().unwrap().to_path_buf();
    let caller_file = NodeId::callable("/repo/tests/t.mts", "testFn", CallableId(2))
        .as_file()
        .unwrap()
        .to_path_buf();
    let caller_site = call_site(&caller_file, "testFn", 2);
    let site = call_site(&enum_file, "enumerate", 11);
    let graph = empty_graph();
    let mut callers = FxHashMap::default();
    callers.insert(enumerator.clone(), vec![&caller_site]);
    let mut nodes: FxHashMap<PathBuf, FxHashMap<CallableId, NodeId>> = FxHashMap::default();
    nodes
        .entry(enum_file)
        .or_default()
        .insert(CallableId(11), enumerator);
    let mut fixture = blank(&graph);
    fixture.escaped = Escapes::with_local(&caller_file, "testFn");
    fixture.callers = callers;
    fixture.nodes = nodes;
    let cause = assemble(fixture)
        .param_cause(0, &parameter_origin(11), &site, &NoFacts, &[], None)
        .expect_err("caller");
    assert_eq!(cause.kind, CauseKind::NonDirectReference);
    let text = cause.detail(std::path::Path::new("/repo"));
    assert!(text.contains("tests/t.mts:1 references `testFn`"), "{text}");
}

#[test]
fn a_file_wide_consume_names_the_forwarded_argument() {
    use no_mistakes_core::codebase::dependencies::extract::CallableId;
    use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
    use no_mistakes_core::codebase::ts_source::module_facts::arguments::PathProvenance;
    use no_mistakes_core::codebase::ts_source::module_facts::TypeScriptModuleFacts;
    use std::sync::Arc;

    let list_file = PathBuf::from("/repo/src/list.mts");
    let caller_file = PathBuf::from("/repo/src/x.mts");
    let list_files = NodeId::callable(&list_file, "listFiles", CallableId(11));
    let gather = NodeId::callable(&caller_file, "gather", CallableId(20));
    let scan = call_site(&list_file, "listFiles", 11);
    let mut forwarded_site = call_site(&caller_file, "gather", 20);
    forwarded_site.line = 94;
    forwarded_site.offset = 50;
    let graph = empty_graph();
    let mut callers = FxHashMap::default();
    callers.insert(list_files.clone(), vec![&forwarded_site]);
    let mut nodes: FxHashMap<PathBuf, FxHashMap<CallableId, NodeId>> = FxHashMap::default();
    nodes
        .entry(list_file.clone())
        .or_default()
        .insert(CallableId(11), list_files);
    nodes
        .entry(caller_file.clone())
        .or_default()
        .insert(CallableId(20), gather);
    let mut fixture = blank(&graph);
    fixture.consumed = super::super::consumers::Consumed::containing(&list_file);
    fixture.callers = callers;
    fixture.nodes = nodes;
    let mut provenance = PathProvenance::default();
    let mut origin = parameter_origin(20);
    origin.param_owner = Some(20);
    provenance.arg_paths.insert(50, vec![(0, Arc::new(origin))]);
    provenance.arg_text.insert(
        50,
        vec![ArgumentText {
            index: 0,
            property: None,
            line: forwarded_site.line,
            text: "root".to_string(),
        }],
    );
    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts {
            path_provenance: Some(Arc::new(provenance)),
            ..TypeScriptModuleFacts::default()
        }));
        __f
    };
    let cause = assemble(fixture)
        .param_cause(0, &parameter_origin(11), &scan, &ArgFacts(facts), &[], None)
        .expect_err("forwarded");
    assert_eq!(cause.kind, CauseKind::ForwardedParameter);
    let text = cause.detail(std::path::Path::new("/repo"));
    assert!(text.contains("src/x.mts:94"), "{text}");
    assert!(text.contains("`root`"), "{text}");
    assert!(!text.contains("declares it"), "{text}");
}

#[test]
fn an_argument_without_a_parameter_source_is_forwarded() {
    let caller_file = PathBuf::from("/repo/src/x.mts");
    let mut forwarded_site = call_site(&caller_file, "gather", 20);
    forwarded_site.offset = 50;
    let graph = empty_graph();
    let mut provenance = PathProvenance::default();
    provenance
        .arg_paths
        .insert(50, vec![(0, Arc::new(parameter_origin(20)))]);
    provenance.arg_text.insert(
        50,
        vec![ArgumentText {
            index: 0,
            property: None,
            line: forwarded_site.line,
            text: "root".to_string(),
        }],
    );
    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts {
            path_provenance: Some(Arc::new(provenance)),
            ..TypeScriptModuleFacts::default()
        }));
        __f
    };
    let steps = assemble(blank(&graph)).caller_steps(
        &forwarded_site,
        super::Parameter {
            linked: &|_, _, _| false,
            index: 0,
            member: None,
            default: None,
            relative: false,
            parents: 0,
            glob: None,
            require_exact: false,
            require_scalar: false,
            suffix: &[],
        },
        &ArgFacts(facts),
        &[],
    );
    let [super::Step::Block(cause)] = steps.as_slice() else {
        panic!("forwarded block");
    };
    assert_eq!(cause.kind, CauseKind::ForwardedParameter);
}

struct ArgFacts(no_mistakes_core::codebase::ts_source::facts::TsFileFacts);

impl no_mistakes_core::codebase::dependencies::graph::TsFactLookup for ArgFacts {
    fn get_ts_facts(
        &self,
        _: &std::path::Path,
    ) -> Option<&no_mistakes_core::codebase::ts_source::facts::TsFileFacts> {
        Some(&self.0)
    }
}
