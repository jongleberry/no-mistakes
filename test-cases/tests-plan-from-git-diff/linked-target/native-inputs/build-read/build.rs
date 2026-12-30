fn main() {
    let _ = include_str!("alias/data.txt");
    println!("cargo:rerun-if-changed=alias/data.txt");
}
