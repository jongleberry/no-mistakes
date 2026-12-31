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

#[cfg(all(test, feature = "own"))]
mod self_check;

#[cfg(all(test, feature = "unused"))]
mod mixed {
    #[test]
    fn enabled() {}
}

#[cfg(all(test, not(feature = "unused")))]
mod mixed;
