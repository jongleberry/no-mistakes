const VALUE: u8 = 1;

#[cfg(test)]
#[path = "."]
mod tests {
    use super::*;
    #[path = "inline_override_tests.rs"]
    mod cases;
}
