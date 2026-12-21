package controls

type Brush struct{}
type Pencil struct{}
type Chalk struct{}

func (Brush) Read() string             { return "" }
func (Brush) Mark(string, string) bool { return true }
func (Pencil) Read() int               { return 1 }
func (Chalk) Mark(string, string) bool { return false }
func (Pencil) Mark(string, int) bool   { return true }
