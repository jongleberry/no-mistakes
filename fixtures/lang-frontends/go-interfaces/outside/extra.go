package outside

type Quill struct{}

func (Quill) Read() int                { return 1 }
func (Quill) Mark(string, string) bool { return true }
