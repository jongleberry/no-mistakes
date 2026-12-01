struct Subject;

fn main() {}

#[cfg(test)]
mod tests {
    use Subject;

    #[test]
    fn constructs_subject() {
        let _ = Subject;
    }
}
