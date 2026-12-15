#[cfg(test)]
mod tests {
    #[test]
    fn uses_saved_helpers() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join("cat");
        let _ = dir;
        let _ = saved_fixture::materialize("cat", "case");
        let _ = fixture("demo");
    }
}
