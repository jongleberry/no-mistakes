use edge_core::custom::custom_test_only;
use edge_core::{AliasedExport, unsafe_abi};

#[test]
fn tests_edges() {
    let _ = custom_test_only();
    let _ = AliasedExport;
    let _ = unsafe_abi();
}

#[test]
fn tests_local_use() {
    use edge_core::sub::fn_local_test_only;
    use edge_core::sub as local_sub;
    let _ = fn_local_test_only();
    let _ = local_sub::fn_local_mod_test_only();
    let _ = edge_core::sub::fn_local_prod_used();
}
