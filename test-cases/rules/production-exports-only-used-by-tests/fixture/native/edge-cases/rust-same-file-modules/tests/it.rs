use edge_same_file::inner::{helper, imported};

#[test]
fn uses_inner() {
    let _ = (helper(), imported());
}
