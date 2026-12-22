mod marker;

#[marker::case]
#[ignore]
fn mod_skip() {}

#[marker::case]
fn mod_clean() {}
