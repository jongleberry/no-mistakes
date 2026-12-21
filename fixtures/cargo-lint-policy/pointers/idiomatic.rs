pub fn address(sample: &u32) -> *const u32 {
    std::ptr::from_ref(sample)
}
