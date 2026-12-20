package shadow

type int string
type Reed struct{}

func (Reed) Read() int                { return "" }
func (Reed) Mark(string, string) bool { return true }
