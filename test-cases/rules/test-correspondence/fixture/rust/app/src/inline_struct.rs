struct Widget { value: bool }
#[cfg(test)]
mod tests {
    #[test]
    fn constructs_widget() {
        let widget = super::Widget { value: true };
        assert!(widget.value);
    }
}
