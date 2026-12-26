#[cfg(test)]
mod uses_x {
    #[test]
    fn checks_x() {
        assert_eq!(kite::x::value(), 1);
    }
}
#[cfg(test)]
mod uses_y {
    #[test]
    fn checks_y() {
        assert_eq!(kite::y::included_value(), 2);
    }
}
