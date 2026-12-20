pub fn fixture_name() -> &'static str {
    "sample"
}

#[cfg(test)]
#[path = "lib/tests.rs"]
mod tests;
