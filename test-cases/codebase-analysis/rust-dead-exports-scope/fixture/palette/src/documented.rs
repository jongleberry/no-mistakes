//! Palette swatch helpers.

/// A swatch value.
#[doc = "Indexed item."]
pub struct Swatch;

/// Swatch alias.
pub type Alias = Swatch;
/// Swatch limit.
pub const LIMIT: usize = 1;
/// Swatch count.
pub static COUNT: usize = 0;

/// Inherent swatch methods.
impl Swatch {
    /// Kind tag.
    pub const KIND: u8 = 1;

    /// Compute a shade.
    pub fn shade(&self) {}
}

/// Nested helper module.
pub mod nested {
    /// Nested function.
    pub fn inner() {}
}
