macro_rules! call { ($($t:tt)*) => { $($t)* } }
pub fn run() -> u32 { call!(core_lib::price::total()) }
