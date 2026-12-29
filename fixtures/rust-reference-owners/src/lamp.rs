pub struct Lamp;
impl crate::Out for Lamp {
    fn tick(&self) {}
    type Mode = ();
}
fn pulse() { crate::core_api::tick(); }
