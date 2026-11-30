fun fetch(item: Int, row: Row = example.store.read_row(item)): Row {
    return row
}

fun load(items: List<Int>, cached: Row) {
    for (item in items) {
        fetch(item, cached)
    }
}
