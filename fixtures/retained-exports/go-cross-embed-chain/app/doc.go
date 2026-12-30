package app

import (
	renderpkg "example.org/promotedchain/render"
	"example.org/promotedchain/wrap"
)

type LocalFormatter interface {
	Title() string
	Body() string
}

type Doc struct{ wrap.Wrapper }

func (Doc) Body() string { return "" }
func (Doc) Extra() int   { return 0 }

var _ LocalFormatter = Doc{}
var _ renderpkg.Formatter = Doc{}
