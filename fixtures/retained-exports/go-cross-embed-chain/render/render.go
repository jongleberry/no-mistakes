package render

type Formatter interface {
	Label() string
	Body() string
}

func Format(f Formatter) {}

type Captioned interface{ Caption() string }
type Summarized interface{ Summary() string }

func Show(Captioned, Summarized) {}
