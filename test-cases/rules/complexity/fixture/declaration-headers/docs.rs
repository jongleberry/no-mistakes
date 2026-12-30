/// Free function.
// no-mistakes-disable-next-line complexity -- free
#[inline]
fn choose(x: bool) -> u8 { if x { 1 } else { 0 } }

struct Sample;
impl Sample {
    #[doc = "Impl method."]
    // no-mistakes-disable-next-line complexity -- method
    #[inline]
    fn method(&self, x: bool) -> u8 { if x { 1 } else { 0 } }
}

trait Defaults {
    /// Trait method.
    #[doc = "More details."]
    // no-mistakes-disable-next-line complexity -- default
    #[doc(hidden)]
    #[inline]
    fn hidden(&self, x: bool) -> u8 { if x { 1 } else { 0 } }

    fn neighbor(&self, x: bool) -> u8 { if x { 1 } else { 0 } }
}
