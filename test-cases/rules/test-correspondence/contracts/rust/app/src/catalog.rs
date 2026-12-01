pub enum Kind { Listed }
pub union Value { pub number: u8 }
pub trait Factory { fn make() -> Kind; }
pub type Tag = Kind;
