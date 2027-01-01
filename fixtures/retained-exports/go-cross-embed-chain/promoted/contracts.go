package promoted

type Access interface {
	Read() int
	Write() int
}

var _ Access = Document{}

// Defined keeps Wrapper's embedded field but drops this direct method.
func (Wrapper) Print() int { return 1 }

type Contract interface {
	Consume([]int)
	Local() int
	Store([]byte)
	Load([]byte)
}

var _ Contract = Combined{}
