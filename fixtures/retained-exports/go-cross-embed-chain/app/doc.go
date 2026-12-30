package app

import (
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

func NewDoc() Doc { return Doc{} }

var Default = NewDoc()

type Collection struct{ First Doc }

var Docs = Collection{First: Default}
