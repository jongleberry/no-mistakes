use std::fs::read_to_string as slurp;

#[test]
fn guard() {
    println!("read");
    for name in ["price.rs"] {
        slurp(name).ok();
    }
}
