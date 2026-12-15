#[cfg(test)]
mod custom {
    macro_rules! generate {
        ($label:literal) => {
            #[test]
            fn generated() {
                assert!(!include_str!("../fixtures/data.txt").is_empty(), "{}", $label);
            }
        };
    }
    pub(crate) use generate as include;
}

#[cfg(test)]
custom::include!("label");
