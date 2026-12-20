pub fn first(values: &[Option<u8>]) -> Option<u8> {
    values.iter().find_map(|value| *value)
}

pub fn present(values: &[Option<u8>]) -> Vec<u8> {
    values.iter().filter_map(|value| *value).collect()
}

pub fn owned(value: &Option<String>) -> Option<String> {
    value.clone()
}
