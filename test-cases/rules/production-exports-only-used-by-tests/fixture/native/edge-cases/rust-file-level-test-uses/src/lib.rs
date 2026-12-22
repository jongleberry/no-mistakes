pub mod alias_consumer;
pub mod glob_consumer;
pub mod inner;

pub fn glob_test_only() -> i32 {
    1
}

pub fn glob_prod_and_test() -> i32 {
    2
}

pub fn glob_prod_only() -> i32 {
    3
}
