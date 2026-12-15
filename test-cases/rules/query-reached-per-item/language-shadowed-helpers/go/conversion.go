package worker

type Box[T any] []T

func run(items []int) {
    for _, item := range items {
        _ = Box[int](items)
        _ = Box[int](example.store.read_row(item))
        handlers[item](item)
    }
}
