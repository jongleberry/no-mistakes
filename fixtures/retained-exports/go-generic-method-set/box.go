package genericmethodset

type Shape interface {
	Area() int
	Label() string
}

type Box[T any] struct{ v T }

func (b Box[T]) Area() int   { return 0 }
func (b Box[T]) Label() T    { return b.v }
func (b Box[T]) Unused() int { return 0 }

var _ Shape = Box[string]{}
