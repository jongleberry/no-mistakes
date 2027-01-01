const GEN: &str = include_str!("gen.rs");

include!("inc.rs");

fn main() {
    println!("{}", GEN.len());
}
