package worker
func each(item Row) bool { example.store.read_row(item); return true }
func run(items []Row) {
    for _, item := range items {
        factory().readRow(item)
        handlers[item](item)
        handlers[0](item)
        _ = func() { example.store.read_row(item) }
        example.store.read_row(

            item)
    }
    if each(item) { example.store.read_row(item) }
}
