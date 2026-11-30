struct Subject;

#[cfg(test)]
mod checks {
    use Subject;

    #[test]
    fn inherited_metadata_keeps_the_default_edition() {
        let _ = Subject;
    }
}
