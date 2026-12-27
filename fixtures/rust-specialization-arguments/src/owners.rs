pub struct Container<T>(pub T);
pub type Octet = u8;
pub type Byte = Container<Octet>;

pub struct Buf<const N: usize>;
const SIZE: usize = 8;
pub type Small = Buf<SIZE>;

use std::primitive::u16 as String;
pub type Wrapped = Container<String>;
