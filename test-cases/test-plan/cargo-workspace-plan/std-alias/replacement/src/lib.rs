#[macro_export]
macro_rules! cfg { ($($args:tt)*) => { include_str!("../data").is_empty() }; }
