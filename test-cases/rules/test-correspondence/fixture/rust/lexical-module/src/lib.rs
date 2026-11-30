#[cfg(test)]
mod tests {
    #[test]
    fn block_module_shadows_crate_name() {
        mod lexical_module {
            pub const VALUE: u8 = 1;
        }

        assert_eq!(lexical_module::VALUE, 1);
    }
}
