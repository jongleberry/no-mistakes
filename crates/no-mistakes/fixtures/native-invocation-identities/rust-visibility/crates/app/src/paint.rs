use crate::palette::Color;
use crate::palette::*;

pub fn mix(color: Color) -> u8 {
    match color {
        Color::Red => 1,
        Color::Blue => 2,
    }
}

pub fn compare() -> u8 {
    4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_the_enum_by_name() {
        use Color::*;
        assert_eq!(mix(Red), 1);
    }

    #[test]
    fn imports_the_enum_through_a_reexport() {
        use crate::Color::*;
        assert_eq!(mix(Blue), 2);
    }

    #[test]
    fn imports_a_module_through_two_globs() {
        use shades::*;
        assert_eq!(dark() + compare(), 7);
    }

    #[test]
    fn imports_an_external_enum() {
        use std::cmp::Ordering::*;
        assert!(matches!(compare().cmp(&4), Equal));
    }
}
