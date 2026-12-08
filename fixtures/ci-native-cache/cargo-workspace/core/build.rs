fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    std::fs::write(
        std::path::Path::new(&out_dir).join("gen.rs"),
        "pub const K: u32 = 7;\n",
    )
    .expect("write generated source");
}
