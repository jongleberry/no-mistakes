pub trait Paint {
    type Output;
    const KIND: u8;
    fn apply(&self);
}
