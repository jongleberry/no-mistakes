const GEN: &str = include_str!("gen.rs");

include!("inc.rs");

fn main() {
    let _ = std::fs::read_to_string("fixtures/data.rs");
    println!("{}", GEN.len());
}
