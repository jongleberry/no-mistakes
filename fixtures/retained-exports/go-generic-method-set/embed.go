package genericmethodset

type Named interface {
	Title() string
	Tag() string
}

type base struct{}

func (base) Title() string { return "" }
func (base) Extra() int    { return 0 }

type Tagged[T any] struct {
	base
	v T
}

func (t Tagged[T]) Tag() T { return t.v }

var _ Named = Tagged[string]{}
