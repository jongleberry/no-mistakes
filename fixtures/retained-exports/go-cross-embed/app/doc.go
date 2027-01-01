package app

import "example.org/crossembed/base"

type Formatter interface {
	Title() string
	Body() string
}

type Doc struct{ base.Base }

func (Doc) Body() string { return "" }
func (Doc) Extra() int   { return 0 }

var _ Formatter = Doc{}
