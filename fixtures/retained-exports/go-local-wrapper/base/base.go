package base

type Base struct{}

func (Base) Title() string { return "title" }
func (Base) Orphan()       {}

type Wrapper struct{ Base }

func NewWrapper() Wrapper { return Wrapper{} }
