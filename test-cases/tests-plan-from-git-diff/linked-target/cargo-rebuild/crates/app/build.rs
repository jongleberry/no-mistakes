fn main() {
    println!("cargo:rerun-if-changed=data/schema.sql");
    let _ = include_str!("data/schema.sql");
}
