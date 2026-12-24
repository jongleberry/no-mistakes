pub mod client;
mod text;
pub use text::trim;

impl client::Client {
    pub fn url(&self) -> i32 {
        1
    }
}
