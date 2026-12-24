pub struct Report {
    pub start: u64,
}

#[cfg(test)]
mod tests {
    use super::Report;

    #[test]
    fn has_an_age() {
        let report = Report { start: 1 };
        assert_eq!(report.age(), 6);
    }
}
