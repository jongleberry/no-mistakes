use crate::analysis::types::DuplicateSelector;

/// Values that repeat another only if their element really gets them.
pub(super) fn print_possible(selectors: &[DuplicateSelector]) {
    if selectors.is_empty() {
        return;
    }
    println!();
    println!("Possible duplicate selectors, if the element gets the value:");
    print(selectors);
}

pub(super) fn print(selectors: &[DuplicateSelector]) {
    for selector in selectors {
        println!(
            "  [{}=\"{}\"]  {}",
            selector.attribute, selector.value, selector.file
        );
    }
}
