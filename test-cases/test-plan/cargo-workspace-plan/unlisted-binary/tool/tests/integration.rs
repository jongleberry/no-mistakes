mod opaque;
#[path = "fixtures/opaque_fixture.rs"]
mod opaque_fixture;
#[path = "../src/gen.rs"]
mod embedded_str;
#[path = "../src/bytes.rs"]
mod embedded_bytes;
#[path = "../src/tmpl.rs"]
mod build_input;
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/data.rs"));

#[test]
fn integration() {}
