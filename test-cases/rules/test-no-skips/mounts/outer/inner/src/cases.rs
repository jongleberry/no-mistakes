use super::{case, other};

#[case]
#[ignore]
fn from_outer() {}

#[other]
#[ignore]
fn from_peer() {}

#[other]
fn enabled() {}
