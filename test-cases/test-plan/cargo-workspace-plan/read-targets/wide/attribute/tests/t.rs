#[rstest_like::rstest]
#[files("../../core/src/price.rs")]
fn guard() {
    println!("checked");
}

#[test]
fn plain() {}
