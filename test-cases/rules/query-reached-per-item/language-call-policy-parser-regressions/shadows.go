package worker

func fetch(item string) {
    _ = "escaped \"quote\""
    _ = `raw
for x`
    example.store.read_row(item)
}

func outer(fetch func(string)) {
    inner := func(items []string) {
        for _, item := range items {
            fetch(item)
        }
    }
    _ = inner
}
