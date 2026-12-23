#[macro_export]
macro_rules! load {
    () => {
        std::fs::read_to_string("data.txt")
    };
}
