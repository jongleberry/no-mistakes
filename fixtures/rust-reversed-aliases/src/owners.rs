#[cfg(not(feature = "reverse"))]
pub struct A;
#[cfg(not(feature = "reverse"))]
pub type B = A;

#[cfg(feature = "reverse")]
pub struct B;
#[cfg(feature = "reverse")]
pub type A = B;

pub struct Container<T>(pub T);
pub type Byte = Container<u8>;
pub type Text = Container<String>;
