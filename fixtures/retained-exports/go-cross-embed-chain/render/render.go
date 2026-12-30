package render

type Formatter interface {
	Label() string
	Body() string
}

func Format(f Formatter) {}
