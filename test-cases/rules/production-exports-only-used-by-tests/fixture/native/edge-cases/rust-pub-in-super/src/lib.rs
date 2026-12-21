pub mod outer;

pub fn only_tested() {}

#[cfg(test)]
mod tests {
    #[test]
    fn uses_scoped() {
        crate::outer::inner::scoped();
        crate::only_tested();
    }
}
