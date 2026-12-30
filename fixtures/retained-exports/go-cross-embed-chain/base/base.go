package base

type Base struct{}

func (Base) Title() string { return "" }
func (Base) Label() string { return "" }
func (Base) Orphan() int   { return 0 }
