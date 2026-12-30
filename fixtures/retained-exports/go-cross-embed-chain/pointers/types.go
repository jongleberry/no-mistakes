package pointers

type Item struct{}

func (*Item) Load([]byte) {}

type Pointer = *Item
