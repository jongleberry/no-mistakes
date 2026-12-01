const LOCAL: u8 = 1;

mod helper {
    use super::LOCAL;

    #[test]
    fn wrong_owner() { assert_eq!(LOCAL, 1); }
}
