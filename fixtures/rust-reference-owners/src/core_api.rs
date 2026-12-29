pub struct Dial<T>(pub T);
impl<T> Dial<T> {
    pub fn tick(&self) {}
}
pub trait Signal {
    fn tick(&self);
    type Mode;
}
pub fn tick() {}
pub type Mode = ();

pub struct Chime;
impl crate::Gong for Chime {
    fn tick(&self) {}
}
