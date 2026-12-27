use crate::codec::encode;

pub struct Frame {
    pub quote: u8,
}

pub fn join<B: AsRef<[u8]>>(x: B) -> B {
    let _s = String::new();
    let _ = encode(&x);
    x
}
