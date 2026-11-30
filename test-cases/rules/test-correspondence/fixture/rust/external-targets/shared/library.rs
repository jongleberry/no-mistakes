pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_library_value() {
        assert_eq!(super::VALUE, 1);
    }
}

pub mod api;
