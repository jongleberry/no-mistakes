package base

type Base struct{}

func (Base) Title() string { return "title" }
func (Base) Orphan()       {}

func (Base) TestOnly() {}
