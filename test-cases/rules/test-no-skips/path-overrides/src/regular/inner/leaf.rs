mod marker;

#[marker::case]
#[ignore]
fn leaf_skip() {}

#[marker::case]
fn leaf_clean() {}
