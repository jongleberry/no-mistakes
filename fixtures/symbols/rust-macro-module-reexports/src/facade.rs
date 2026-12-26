cfg_if::cfg_if! {
    if #[cfg(unix)] {
        mod hidden;
    }
}
pub use hidden::probe;
