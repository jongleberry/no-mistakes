pub fn render_std() -> String {
    std::format!("{}", crate::codec::quote(b"hi"))
}
