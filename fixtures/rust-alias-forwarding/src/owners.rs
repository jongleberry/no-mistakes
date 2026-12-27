pub struct Container<T, U = ()>(pub T, pub U);
pub trait Trait {
    type Item;
}
impl Trait for String {
    type Item = u8;
}

pub type A<T> = Container<<T as Trait>::Item>;
pub type B = A<String>;
pub type Identity<T = u8> = Container<T>;
pub type Defaulted = Identity;
pub type Text = Identity<String>;
pub type Forward<T> = A<T>;
pub type Chained = Forward<String>;
pub type Project<T> = Identity<<T as Trait>::Item>;
pub type Reverse = Project<String>;
pub type Wrapped<T> = Container<Vec<T>>;
pub type List = Wrapped<String>;
pub type Pair<T, U = u8> = Container<U, T>;
pub type Swapped = Pair<String>;
pub type Twice<T> = Container<T, T>;
pub type Repeated = Twice<String>;
pub type Borrow<'a, T> = Container<&'a T>;
pub type Ref<'a> = Borrow<'a, String>;
pub type Array<T, const N: usize = 2> = Container<[T; N]>;
pub type Two = Array<String>;
pub type Byte = Container<u8>;
