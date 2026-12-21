#[path = "cycle.rs"]
mod again;

#[again::probe]
#[ignore]
fn recursive() {}
