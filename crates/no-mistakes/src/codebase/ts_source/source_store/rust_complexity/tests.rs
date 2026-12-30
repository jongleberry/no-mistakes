use super::{parse_rust_complexity, SourceStore};
use crate::codebase::ts_source::FileInventory;
use std::path::Path;
use std::sync::Arc;

const OPERANDS: usize = 10_000;

fn deep_boolean_chain(operands: usize) -> String {
    let mut source = String::from("fn deep(a: bool) -> bool {\n    ");
    for index in 0..operands {
        if index > 0 {
            source.push_str(" && ");
        }
        source.push('a');
    }
    source.push_str("\n}\n");
    source
}

#[test]
fn rust_complexity_handles_deep_boolean_chain_without_overflow() {
    let inventory = Arc::new(FileInventory::from_paths(&[]));
    let store = SourceStore::new(inventory);
    let source = deep_boolean_chain(OPERANDS);

    let direct = parse_rust_complexity(Path::new("deep.rs"), &source, "deep.rs", &|_| None)
        .expect("deep Rust boolean chain should parse and score directly");
    assert_eq!(direct.functions.len(), 1);
    assert_eq!(direct.functions[0].name, "deep");
    assert_eq!(direct.functions[0].complexity, OPERANDS as u32);

    let report = store
        .rust_complexity(Path::new("deep.rs"), &source, "deep.rs")
        .expect("deep Rust boolean chain should parse and score");

    assert_eq!(report.functions.len(), 1);
    assert_eq!(report.functions[0].name, "deep");
    assert_eq!(report.functions[0].complexity, OPERANDS as u32);
}
