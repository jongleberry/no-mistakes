#[test]
fn r(){ let dir=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(std::env::var("D").unwrap()); let s=std::fs::read_to_string(dir).unwrap(); assert!(s.contains("total")); }
