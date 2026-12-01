#[cfg(test)]
mod tests {
    trait Local {
        const VALUE: u8;
    }

    #[allow(non_camel_case_types)]
    fn generic_helper<generic_shadow: Local>() -> u8 {
        generic_shadow::VALUE
    }

    struct Example;

    impl Local for Example {
        const VALUE: u8 = 1;
    }

    impl Example {
        #[allow(non_camel_case_types)]
        fn generic_method<generic_shadow: Local>() -> u8 {
            generic_shadow::VALUE
        }
    }

    #[allow(non_camel_case_types)]
    trait LocalReader<generic_shadow: Local> {
        fn inherited_generic() -> u8 {
            generic_shadow::VALUE
        }
    }

    impl LocalReader<Example> for Example {}

    trait LocalAlias = Local;

    trait Carrier {
        type Item;
        carrier_items!();
    }

    impl Carrier for Example {
        type Item = u8;
        carrier_items!();
    }

    #[test]
    fn checks_local_generics() {
        assert_eq!(generic_helper::<Example>(), 1);
        assert_eq!(Example::generic_method::<Example>(), 1);
        assert_eq!(Example::inherited_generic(), 1);
    }
}
