package controls

type Hidden interface {
	Read() int
	private()
}

type Extended interface {
	Hidden
	Read() int
}

type Empty interface{}
type Bucket[T any] struct{}
type Customized interface {
	Read() Brush
}
type Variable interface {
	Read(...int) int
}

type Painter interface {
	Paint(Brush)
}

type Loop = Cycle
type Cycle = Loop
type Circular interface {
	Draw(Loop)
}

type Duplicate = byte
type Duplicate = rune
type Ambiguous interface {
	Draw(Duplicate)
}

type Generic[T any] interface {
	Read() int
}

type Literal = interface {
	Read() int
}
