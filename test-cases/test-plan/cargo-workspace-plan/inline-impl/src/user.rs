pub fn doubled() -> usize {
    crate::leaf::base() * 2
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_four() {
        assert_eq!(super::doubled(), 4);
    }
}
