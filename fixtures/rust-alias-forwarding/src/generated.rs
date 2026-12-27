macro_rules! types {
    () => {
        pub type String = u8;
    };
}
types!();

pub type Byte = crate::owners::Container<String>;

impl crate::owners::Container<String> {
    pub fn generated() {}
}
