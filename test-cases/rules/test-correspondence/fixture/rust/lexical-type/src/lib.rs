#[cfg(test)]
mod tests {
    #[test]
    fn block_type_shadows_crate_name() {
        #[allow(non_camel_case_types)]
        struct lexical_type;

        impl lexical_type {
            const VALUE: u8 = 1;
        }

        {
            assert_eq!(lexical_type::VALUE, 1);
        }
    }
}
