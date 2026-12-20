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
