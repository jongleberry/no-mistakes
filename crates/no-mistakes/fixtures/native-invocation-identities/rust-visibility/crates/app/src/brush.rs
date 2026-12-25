use crate::palette::*;

pub fn stroke(color: Color) -> u8 {
    match color {
        Color::Red => 5,
        Color::Blue => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_the_enum_through_a_glob() {
        use Color::*;
        assert_eq!(stroke(Red), 5);
    }

    #[test]
    fn imports_two_enums_in_one_block() {
        use Color::*;
        use Finish::*;
        assert!(matches!(Matte, Matte | Gloss));
        assert_eq!(stroke(Blue), 6);
    }
}
