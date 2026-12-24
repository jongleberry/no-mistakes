#[cfg(test)]
extern crate alloc;

#[cfg(test)]
pub(crate) use alloc::vec::Vec as List;

#[cfg(test)]
pub(crate) union Bits {
    pub(crate) number: u32,
}

#[cfg(test)]
extern "C" {
    fn abs(number: i32) -> i32;
}

#[test]
fn starts_empty() {
    assert!(List::<u32>::new().is_empty());
}
