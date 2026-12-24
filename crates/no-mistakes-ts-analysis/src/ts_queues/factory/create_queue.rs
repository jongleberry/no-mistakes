pub fn find_create_queue_line(
    source: &str,
    factory_specifier: &str,
    factory_function: &str,
) -> Option<u32> {
    find_queue_factory_facts(source, factory_specifier, factory_function).0
}
