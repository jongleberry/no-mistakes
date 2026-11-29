package worker

func callbacks(items []string) {
    items.forEach(func(item string) {
        example.store.read_row(item)
    })
}
