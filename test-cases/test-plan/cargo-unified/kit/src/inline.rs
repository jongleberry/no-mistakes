#[cfg(test)]
mod tests {
    #[cfg(feature = "dev")]
    mod json {
        #[test]
        fn encode() {}
    }

    #[test]
    fn plain() {}
}
