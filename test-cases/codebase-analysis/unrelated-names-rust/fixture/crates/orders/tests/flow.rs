use orders::{Cart, Store};
use testkit::probe;
use testkit::Builder;

#[test]
fn flow() {
    let _ = (Builder, Store, Cart.total_cents(), probe::Probe.poke_probe());
}
