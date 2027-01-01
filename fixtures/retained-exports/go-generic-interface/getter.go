package genericiface

type Getter[T any] interface {
	Get() int
}

type Peeker = interface {
	Peek() int
}

type Counter int

func (c Counter) Get() int    { return int(c) }
func (c Counter) Peek() int   { return int(c) }
func (c Counter) Unused() int { return 0 }

var _ Getter[int] = Counter(0)
var _ Peeker = Counter(0)
