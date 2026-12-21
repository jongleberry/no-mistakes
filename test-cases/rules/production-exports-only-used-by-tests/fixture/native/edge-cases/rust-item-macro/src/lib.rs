macro_rules! make_public {
    ($name:ident) => {
        pub fn $name() -> u8 {
            1
        }
    };
}

make_public!(generated);

pub fn visible() -> u8 {
    2
}
