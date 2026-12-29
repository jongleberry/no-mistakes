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
    let index = Index::new(&facts, "Read");
    for key in ["Sensor", "Meters.Sensor"] {
        let owners: Vec<_> = index
            .candidates(key)
            .map(|(_, d)| d.owner_type.as_deref())
            .collect();
        assert_eq!(owners, [Some("Sensor")]);
    }
    assert_eq!(index.candidates("Missing").count(), 0);
}
