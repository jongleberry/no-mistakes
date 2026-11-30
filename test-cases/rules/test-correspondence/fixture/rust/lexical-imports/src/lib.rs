extern crate self as subject;

pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn sibling_import_does_not_escape() {
        {
            use std::time as subject;
            let _ = subject::UNIX_EPOCH;
        }
        assert_eq!(subject::VALUE, 1);
    }
}

extern crate self as _;
