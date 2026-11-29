pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn via_reexport() { assert_eq!(crate::alias_api::VALUE, 1); }
}
