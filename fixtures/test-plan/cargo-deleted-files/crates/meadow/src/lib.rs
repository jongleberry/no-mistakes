pub mod grain;
pub mod shared;

pub fn note() -> &'static str {
    include_str!("note.txt")
}
