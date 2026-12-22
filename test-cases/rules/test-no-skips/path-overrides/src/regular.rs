mod marker;
mod inner {
    #[path = "leaf.rs"]
    mod picked;
}

#[marker::case]
#[ignore]
fn regular_skip() {}

#[marker::case]
fn regular_clean() {}
