define_handlers! {
    pub fn first(flag: bool) -> Option<&'static str> {
        if flag {
            return None;
        }
        Some("first")
    }

    pub fn second(flag: bool) -> Option<&'static str> {
        if flag {
            return None;
        }
        Some("second")
    }
}
