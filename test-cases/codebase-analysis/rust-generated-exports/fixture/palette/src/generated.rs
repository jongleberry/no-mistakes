macro_rules! tint {
    () => {
        pub fn shade(&self) {}
    };
}

pub struct Swatch;
impl Swatch {
    tint!();
}
