mod handlers;

fn main() {}

#[cfg(test)]
mod tests {
    #[test]
    fn helper_runs() {
        let _ = super::handlers::test_helper();
    }
}
