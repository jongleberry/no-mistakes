mod redundant;
mod r#type;
#[cfg_attr(test, path = "alternate.rs")]
mod redirected;
mod plain;

mod other {
    mod redundant { #[test] fn case() {} }
    mod r#type { #[test] fn case() {} }
    mod redirected { #[test] fn case() {} }
    mod plain { #[test] fn case() {} }
}

mod outer {
    mod r#match;
}
mod sibling {
    mod outer {
        mod r#match { #[test] fn case() {} }
    }
}
