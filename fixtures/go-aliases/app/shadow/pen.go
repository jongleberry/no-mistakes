package shadow

type Pen struct{}

func (Pen) Read() uint8                       { return 0 }
func (Pen) Draw(int32, Pigment) (rune, error) { return 0, nil }

type Pigment = byte
type byte string
