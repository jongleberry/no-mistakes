const VALUE: u8 = 1;

fn main() {
    assert_eq!(VALUE, 1);
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_crate_root() {
        assert_eq!(crate::VALUE, 1);
    }
}
