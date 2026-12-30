package shapes

type Generic[T any] struct{}

func (Generic[T]) Consume([]int)  {}
func (Generic[T]) Unneeded([]int) {}
