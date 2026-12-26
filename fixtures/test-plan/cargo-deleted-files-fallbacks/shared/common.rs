pub fn shared_data() -> &'static str {
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shared_data.txt"))
}
