use super::READERS;
use crate::codebase::dependencies::graph::rust_test_facts::{syntax, uncertainty, RustTestFacts};
use crate::fx::PathSet;
use std::path::Path;

fn counts_as_reading(source: &str) -> bool {
    let parsed = syntax::project(&syn::parse_file(source).unwrap());
    let mut facts = RustTestFacts::default();
    let file = Path::new("helper.rs");
    let nested = PathSet::default();
    uncertainty::record_shared_scan(&mut facts, &nested, file, Some(&parsed), None);
    facts.reading_files.contains_key(file)
}

#[test]
fn no_new_name_hides_a_reader() {
    for name in READERS {
        for source in [
            format!("use other::{name} as Renamed;\nfn f() {{ Renamed(); }}"),
            format!("pub use other::{name} as renamed;"),
            format!("use other::{{{name} as Renamed}};\nfn f() {{ println!(); }}"),
        ] {
            assert!(counts_as_reading(&source), "{source}");
        }
    }
    assert!(!counts_as_reading("use std::sync::Arc as Command2;"));
}

#[test]
fn a_reader_counts_wherever_it_is_written() {
    for source in [
        "fn f() -> impl Sized + use<> { std::process::Command::new(\"cat\") }",
        "macro_rules! format { () => {} }\nfn f() { format!(); x.exists(); }",
        "fn f() { lock.read(); }",
        "#[doc = include_str!(\"a.md\")]\nstruct Documented;",
    ] {
        assert!(counts_as_reading(source), "{source}");
    }
    for source in [
        "#[path = \"../a.rs\"]\nmod a;",
        "/// See ../README.md.\nfn f() {}",
        "fn f() -> impl Sized + use<> { 1 }",
    ] {
        assert!(!counts_as_reading(source), "{source}");
    }
}
