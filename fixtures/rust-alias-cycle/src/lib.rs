pub mod calls;
pub mod indirect;
pub mod longer;
pub mod recursive;
pub mod shared;

// Intentionally invalid. No alias here reaches a concrete declaration.
pub type A = B;
pub type B = A;
pub type C = A;
pub type D = C;
pub type E = D;

pub type Recursive = Recursive;

impl Recursive {
    pub fn start() {}
}
