mod outer {
    mod inner {
        include!("shared.rs");
    }
}
mod sibling {
    include!("shared.rs");
}
