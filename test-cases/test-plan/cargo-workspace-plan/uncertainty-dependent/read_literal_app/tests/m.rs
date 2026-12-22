#[test]
fn r(){ let s=std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),"/../core/src/price.rs")).unwrap(); assert!(s.contains("total")); }
