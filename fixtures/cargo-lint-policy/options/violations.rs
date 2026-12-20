pub fn first(values: &[Option<u8>]) -> Option<u8> {
    values.iter().filter_map(|value| *value).next()
}

pub fn present(values: &[Option<u8>]) -> Vec<u8> {
    values.iter().flat_map(|value| *value).collect()
}

pub fn owned(value: &Option<String>) -> Option<String> {
    value.as_ref().cloned()
}
