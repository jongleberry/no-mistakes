use super::Index;
use crate::codebase::dotnet::{parse_csharp_file_with_sources, DotnetFactMap};
use std::path::Path;

#[test]
fn csharp_extension_callers_index_only_the_requested_owner() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/symbols/extension-visibility/Lib");
    let mut facts = DotnetFactMap::default();
    for name in ["Wrapper.cs", "Gauge.cs", "Controls.cs"] {
        let path = root.join(name);
        let file = parse_csharp_file_with_sources(&path, None, None, true).unwrap();
        facts.files.insert(path, file);
    }
    let index = Index::new(&facts, |name| name == "Read");
    let owners: Vec<_> = index
        .candidates("Meters.Sensor")
        .map(|(_, d)| d.owner_type.as_deref())
        .collect();
    assert_eq!(owners, [Some("Sensor")]);
    assert_eq!(index.candidates("Sensor").count(), 0);
    assert_eq!(index.candidates("Missing").count(), 0);
}

#[test]
fn literal_extension_receiver_stays_unresolved_in_call_graph() {
    use crate::codebase::analysis_session::PathInterner;
    use crate::codebase::dependencies::graph::CallTraversal;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports/labels/Program.cs");
    let file = parse_csharp_file_with_sources(&path, None, None, true).unwrap();
    let call = file
        .invocations
        .invocations
        .iter()
        .find(|call| call.source_callee == "3.Stamp")
        .unwrap();
    let key = (
        call.start_byte as u32,
        call.invocation_kind,
        call.source_callee.len(),
    );
    let mut facts = DotnetFactMap::default();
    facts.files.insert(path.clone(), file);
    let output = super::super::resolve_dotnet_invocations(
        &facts,
        CallTraversal::Direct,
        &PathInterner::new(),
    );
    assert!(output.unknowns[&path].contains_key(&key));
}
