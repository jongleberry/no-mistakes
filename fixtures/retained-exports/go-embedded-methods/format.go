package roster

type formatter interface {
	Title() string
	Body() string
}

type base struct{}

func (base) Title() string { return "" }

type doc struct{ base }

func (doc) Body() string { return "" }
func (doc) Extra() int   { return 0 }

var _ formatter = doc{}
