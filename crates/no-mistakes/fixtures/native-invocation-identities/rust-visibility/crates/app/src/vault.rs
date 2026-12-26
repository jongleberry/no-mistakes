mod door;

pub mod hall {
    pub fn enters() -> u8 {
        use super::door::*;
        open() + unlock()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proves_vault_targets() {
        assert_eq!(hall::enters(), 3);
    }
}
