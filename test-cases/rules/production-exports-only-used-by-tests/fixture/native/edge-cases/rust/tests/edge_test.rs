use edge_core::custom::custom_test_only;
use edge_core::{AliasedExport, unsafe_abi};

#[test]
fn tests_edges() {
    let _ = custom_test_only();
    let _ = AliasedExport;
    let _ = unsafe_abi();
}
