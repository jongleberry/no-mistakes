include!("items.rs");
include!(r#"items.rs"#);
include!("fixtures/ignored.rs");
include!("test-cases/ignored.rs");
// include!("comment.rs");
const VALUES: &[u8] = &include!("values.rs");
