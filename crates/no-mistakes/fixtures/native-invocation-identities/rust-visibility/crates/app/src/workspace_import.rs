pub fn starts_the_module() -> u8 {
    use engine::engine;
    engine::start()
}

pub fn starts_the_crate() -> u8 {
    engine::start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proves_workspace_import_targets() {
        assert_eq!(starts_the_module(), 2);
        assert_eq!(starts_the_crate(), 1);
    }
}
