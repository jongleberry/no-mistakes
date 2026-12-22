use crate::second::*;

#[crate::first::case]
#[ignore]
fn first_skip() {}

#[case]
#[ignore]
fn second_skip() {}

#[crate::partial::case]
#[ignore]
fn available_skip() {}

#[crate::first::case]
fn first_clean() {}

#[case]
fn second_clean() {}
