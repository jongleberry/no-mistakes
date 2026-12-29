use crate::core_api::tick;
pub struct Dial;
impl crate::Beacon for Dial {
    fn tick(&self) {}
    type Mode = ();
}
fn run(d: Dial, x: crate::core_api::Dial<u8>) {
    use crate::Beacon;
    tick();
    d.tick();
    Dial::tick(&d);
    <crate::core_api::Dial<u8>>::tick(&x);
    <Dial as crate::Beacon>::tick(&d);
}
fn generic<T: crate::Beacon>(v: T) {
    <T>::tick(&v);
}
type Setting<T: crate::Beacon> = <T>::Mode;
