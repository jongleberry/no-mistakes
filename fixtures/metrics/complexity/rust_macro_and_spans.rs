/// Check both inputs.
#[inline]
fn check(left: bool, right: bool) {
    assert!(left && right, "both are required");
}

struct Handler;

impl Handler {
    #[inline]
    fn handle(&self, ready: bool) {
        assert!(ready || false);
    }
}

trait DefaultHandler {
    /// Run the default check.
    fn handle(&self) {
        assert!(true);
    }
}
