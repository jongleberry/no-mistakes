extern crate subject;

mod core {
    pub use subject::println;
}

#[path = "render/child.rs"]
mod child;
