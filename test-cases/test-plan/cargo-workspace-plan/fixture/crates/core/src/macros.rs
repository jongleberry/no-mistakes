macro_rules! local_helper {
    () => {
        42
    };
}

pub fn with_local_macro() -> i32 {
    local_helper!()
}
