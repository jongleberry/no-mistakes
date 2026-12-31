#[cfg(all(feature = "serde", test))]
mod gated;
pub struct Kit;

#[cfg(feature = "unused")]
#[path = "disabled.rs"]
mod choice;

#[cfg(not(feature = "unused"))]
#[path = "alternative.rs"]
mod choice;

mod inline;
mod dormant;
