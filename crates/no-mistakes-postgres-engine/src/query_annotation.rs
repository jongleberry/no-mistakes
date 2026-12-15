//! Prepared syntax of a leading query annotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadProof {
    Literal,
    Missing,
    Unproven,
}
pub mod heads;
