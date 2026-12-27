pub use crate::values::COUNT;

pub fn show() {
    println!("{}", format!("{COUNT}"));
}

pub fn label() -> String {
    format!("count: {}", std::format!("{COUNT}"))
}
