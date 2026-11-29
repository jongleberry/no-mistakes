pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    mod example_shadow {
        pub const LOCAL: u8 = 1;
    }

    #[test]
    fn local_spelling() { assert_eq!(example_shadow::LOCAL, 1); }
}
