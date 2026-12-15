pub fn macro_val() -> i32 {
    2
}

#[cfg(test)]
mod tests {
    custom_test_macro!();
}
