#[cfg(feature = "png")]
pub const PNG: bool = true;
#[cfg(not(feature = "png"))]
pub const PNG: bool = false;
