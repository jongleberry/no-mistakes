#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::time as cfg_alias;
    #[cfg(not(unix))]
    use std::time as cfg_alias;

    #[test]
    fn platform_imports_shadow_crate_name() {
        let _ = cfg_alias::UNIX_EPOCH;
    }
}
