use glob::{glob, glob as find, glob_with};
use std::fs::{self, read_dir as list};
use walkdir::WalkDir as Walk;

#[test]
fn scans_the_checkout() {
    glob(concat!(env!("CARGO_MANIFEST_DIR"), "/src/*.rs")).unwrap();
    find(concat!(env!("CARGO_MANIFEST_DIR"), "/src/*.rs")).unwrap();
    glob_with(concat!(env!("CARGO_MANIFEST_DIR"), "/src/*.rs"), Default::default()).unwrap();
    list(env!("CARGO_MANIFEST_DIR")).unwrap();
    fs::read_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
    Walk::new(env!("CARGO_MANIFEST_DIR"));
}

#[test]
fn scans_a_fixture() {
    glob(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/*.rs")).unwrap();
    Walk::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures"));
}
