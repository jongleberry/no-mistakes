impl crate::owners::Container<u8> {
    pub fn open() {}
}

impl<const N: usize> crate::owners::Buf<N> {
    pub fn read() {}
}

impl crate::owners::Container<u16> {
    pub fn unlock() {}
}
