package controls

type Stylus struct{}

func (Stylus) Read() int                { return 1 }
func (Stylus) Mark(string, string) bool { return true }
