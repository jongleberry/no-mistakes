pub fn size(value: &Option<&str>) -> Option<usize> {
    value.map(str::len)
}
