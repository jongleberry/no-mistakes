pub mod sub;

pub trait Render {
    fn render(&self) -> &'static str;
}

#[macro_export]
macro_rules! emit_tag {
    () => {
        "tag"
    };
}
