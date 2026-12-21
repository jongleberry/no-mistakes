use edge_r9::inner_items::{glob_helper, glob_test_only};

#[test]
fn uses_exports() {
    let _ = (
        glob_helper(),
        glob_test_only(),
        edge_r9::helpers::const_only(),
        edge_r9::outer::inner::nested_helper(),
    );
}
