func fetch(_ item: Int, row: Row = example.store.read_row(0)) -> Row {
    return row
}

func load(_ items: [Int]) {
    for item in items {
        fetch(item)
    }
}
