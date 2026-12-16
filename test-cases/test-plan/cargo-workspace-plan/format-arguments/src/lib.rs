pub fn render(label: &str, n: usize) -> String {
    format!("{label}: {} ({})", n, n.saturating_add(1))
}
