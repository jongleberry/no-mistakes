const VALUE: u8 = 1;

#[cfg(test)]
#[path = "inline_override"]
mod tests {
    use super::*;
    #[path = "inline_override_tests.rs"]
    mod cases;
}
