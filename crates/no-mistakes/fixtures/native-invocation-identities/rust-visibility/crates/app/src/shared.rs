pub fn open() -> u8 {
    level()
}

pub(crate) fn level() -> u8 {
    1
}

pub(super) fn depth() -> u8 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_level() {
        assert_eq!(level() + depth(), 3);
    }

    #[test]
    fn reads_the_level_beside_a_crate_glob() {
        use crate::models::*;
        assert_eq!(build().level, level());
    }
}
