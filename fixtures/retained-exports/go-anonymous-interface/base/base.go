package base

type Item struct{}

func (Item) Param() string  { return "param" }
func (Item) Result() string { return "result" }
func (Item) Field() string  { return "field" }
func (Item) Local() string  { return "local" }
func (Item) Orphan()        {}
