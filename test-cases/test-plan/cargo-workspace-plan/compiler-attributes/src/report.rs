pub struct Report {
    pub start: u64,
}

#[cfg(test)]
mod tests {
    use super::Report;

    #[test]
    fn starts_at_one() {
        assert_eq!(Report::default().clone().start, 1);
    }
}
