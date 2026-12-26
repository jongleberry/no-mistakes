pub struct Swatch;

pub type Alias = Swatch;
pub const LIMIT: usize = 1;
pub static COUNT: usize = 0;

impl Swatch {
    pub const KIND: u8 = 1;

    pub fn shade(&self) {}
}

pub mod nested {
    pub fn inner() {}
}
